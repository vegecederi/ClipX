//! Pure-Rust, fail-closed Sigstore v0.3 bundle verifier for GitHub Artifact Attestations.
//!
//! Verifies:
//! 1. Rekor transparency log entry (pinned public key SET signature + body binding + RFC 6962 Merkle proof)
//! 2. Fulcio X.509 certificate chain against the pinned Sigstore Public Good root CA at Rekor's signed time
//! 3. Fulcio GitHub Actions OIDC extensions (repo, workflow, tag ref, push trigger, github-hosted runner, public visibility)
//! 4. DSSE v1 envelope PAE ECDSA P-256 signature using the verified leaf certificate public key
//! 5. in-toto v1 SLSA provenance subject binding (exact artifact filename + SHA-256 digest)
use crate::github::{OFFICIAL_WORKFLOW_PATH, hex_lower};
use crate::sigstore_roots::{
    FULCIO_INTERMEDIATE_2022_B64, FULCIO_ROOT_2022_B64, REKOR_LOG_KEYS, TlogKeyKind,
};
use anyhow::{Context, Result, bail, ensure};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use ring::signature;
use rustls_pki_types::{CertificateDer, TrustAnchor, UnixTime};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::time::Duration;
use webpki::{EndEntityCert, KeyUsage, anchor_from_trusted_cert};

const BUNDLE_MEDIA_TYPE: &str = "application/vnd.dev.sigstore.bundle.v0.3+json";
const IN_TOTO_PAYLOAD_TYPE: &str = "application/vnd.in-toto+json";
const IN_TOTO_STATEMENT_V1: &str = "https://in-toto.io/Statement/v1";
const SLSA_PROVENANCE_V1: &str = "https://slsa.dev/provenance/v1";
const GITHUB_OIDC_ISSUER: &str = "https://token.actions.githubusercontent.com";

// Extended Key Usage: id-kp-codeSigning (1.3.6.1.5.5.7.3.3)
const EKU_CODE_SIGNING: &[u8] = &[43, 6, 1, 5, 5, 7, 3, 3];

// X.509 Extension OIDs (DER encoded body bytes)
const OID_SAN: &[u8] = &[85, 29, 17]; // 2.5.29.17
const OID_FULCIO_ISSUER_V2: &[u8] = &[43, 6, 1, 4, 1, 131, 191, 48, 1, 8]; // 1.3.6.1.4.1.57264.1.8
const OID_FULCIO_SIGNER_URI: &[u8] = &[43, 6, 1, 4, 1, 131, 191, 48, 1, 9]; // 1.3.6.1.4.1.57264.1.9
const OID_FULCIO_RUNNER_ENV: &[u8] = &[43, 6, 1, 4, 1, 131, 191, 48, 1, 11]; // 1.3.6.1.4.1.57264.1.11
const OID_FULCIO_SOURCE_REPO_URI: &[u8] = &[43, 6, 1, 4, 1, 131, 191, 48, 1, 12]; // 1.3.6.1.4.1.57264.1.12
const OID_FULCIO_SOURCE_REPO_REF: &[u8] = &[43, 6, 1, 4, 1, 131, 191, 48, 1, 14]; // 1.3.6.1.4.1.57264.1.14
const OID_FULCIO_BUILD_SIGNER_URI: &[u8] = &[43, 6, 1, 4, 1, 131, 191, 48, 1, 18]; // 1.3.6.1.4.1.57264.1.18
const OID_FULCIO_BUILD_TRIGGER: &[u8] = &[43, 6, 1, 4, 1, 131, 191, 48, 1, 20]; // 1.3.6.1.4.1.57264.1.20
const OID_FULCIO_REPO_VISIBILITY: &[u8] = &[43, 6, 1, 4, 1, 131, 191, 48, 1, 22]; // 1.3.6.1.4.1.57264.1.22

/// Expected provenance identity enforced on every update artifact.
#[derive(Clone, Debug)]
pub struct ExpectedProvenance<'a> {
    pub repo_slug: &'a str,
    pub workflow_path: &'a str,
    pub tag_name: &'a str,
    pub asset_name: &'a str,
    pub asset_sha256: [u8; 32],
    pub checksums_sha256: Option<[u8; 32]>,
}

impl<'a> ExpectedProvenance<'a> {
    pub fn official(
        tag_name: &'a str,
        asset_name: &'a str,
        asset_sha256: [u8; 32],
        checksums_sha256: Option<[u8; 32]>,
    ) -> Self {
        Self {
            repo_slug: crate::github::OFFICIAL_REPO_SLUG,
            workflow_path: OFFICIAL_WORKFLOW_PATH,
            tag_name,
            asset_name,
            asset_sha256,
            checksums_sha256,
        }
    }

    fn expected_ref(&self) -> String {
        format!("refs/tags/{}", self.tag_name)
    }

    fn expected_repo_uri(&self) -> String {
        format!("https://github.com/{}", self.repo_slug)
    }

    fn expected_signer_uri(&self) -> String {
        format!(
            "https://github.com/{}/{}@refs/tags/{}",
            self.repo_slug, self.workflow_path, self.tag_name
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedProvenance {
    pub signer_uri: String,
    pub log_index: String,
    pub integrated_time: i64,
}

#[derive(Deserialize)]
struct AttestationsResponse {
    attestations: Vec<AttestationRecord>,
}

#[derive(Deserialize)]
struct AttestationRecord {
    bundle: SigstoreBundle,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SigstoreBundle {
    media_type: String,
    verification_material: VerificationMaterial,
    dsse_envelope: DsseEnvelope,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VerificationMaterial {
    certificate: Option<RawCert>,
    tlog_entries: Vec<TlogEntry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCert {
    raw_bytes: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TlogEntry {
    log_index: String,
    log_id: LogId,
    kind_version: KindVersion,
    integrated_time: String,
    inclusion_promise: Option<InclusionPromise>,
    inclusion_proof: Option<InclusionProof>,
    canonicalized_body: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LogId {
    key_id: String,
}

#[derive(Deserialize)]
struct KindVersion {
    kind: String,
    version: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct InclusionPromise {
    signed_entry_timestamp: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct InclusionProof {
    log_index: String,
    root_hash: String,
    tree_size: String,
    hashes: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DsseEnvelope {
    payload: String,
    payload_type: String,
    signatures: Vec<DsseSignature>,
}

#[derive(Deserialize)]
struct DsseSignature {
    sig: String,
}

#[derive(Deserialize)]
struct InTotoStatement {
    #[serde(rename = "_type")]
    statement_type: String,
    #[serde(rename = "predicateType")]
    predicate_type: String,
    subject: Vec<InTotoSubject>,
}

#[derive(Deserialize)]
struct InTotoSubject {
    name: String,
    digest: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RekorBody {
    api_version: String,
    kind: String,
    spec: RekorDsseSpec,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RekorDsseSpec {
    payload_hash: RekorHash,
    signatures: Vec<RekorSig>,
}

#[derive(Deserialize)]
struct RekorHash {
    algorithm: String,
    value: String,
}

#[derive(Deserialize)]
struct RekorSig {
    signature: String,
    verifier: String,
}

/// Verifies a GitHub Artifact Attestations API JSON response against `expected`.
/// Fails closed if no bundle passes every cryptographic and policy check.
pub fn verify_github_attestations(
    attestations_json: &[u8],
    expected: &ExpectedProvenance<'_>,
) -> Result<VerifiedProvenance> {
    let parsed: AttestationsResponse =
        serde_json::from_slice(attestations_json).context("Invalid attestations JSON")?;
    ensure!(
        !parsed.attestations.is_empty(),
        "No provenance attestations found for this artifact"
    );
    let mut last_err: Option<anyhow::Error> = None;
    for rec in parsed.attestations {
        match verify_bundle(&rec.bundle, expected) {
            Ok(verified) => return Ok(verified),
            Err(err) => {
                tracing::debug!(error = %err, "Attestation bundle rejected");
                last_err = Some(err);
            }
        }
    }
    Err(last_err.unwrap_or_else(|| {
        anyhow::anyhow!("No valid attestation bundle matched provenance policy")
    }))
}

fn verify_bundle(
    bundle: &SigstoreBundle,
    expected: &ExpectedProvenance<'_>,
) -> Result<VerifiedProvenance> {
    ensure!(
        bundle.media_type == BUNDLE_MEDIA_TYPE,
        "Unsupported Sigstore bundle mediaType: {}",
        bundle.media_type
    );
    let cert_b64 = bundle
        .verification_material
        .certificate
        .as_ref()
        .context("Bundle missing Fulcio leaf certificate")?;
    let leaf_der = B64
        .decode(&cert_b64.raw_bytes)
        .context("Invalid base64 leaf certificate")?;

    ensure!(
        bundle.dsse_envelope.payload_type == IN_TOTO_PAYLOAD_TYPE,
        "Unexpected DSSE payloadType"
    );
    let payload_bytes = B64
        .decode(&bundle.dsse_envelope.payload)
        .context("Invalid base64 DSSE payload")?;
    ensure!(
        !bundle.dsse_envelope.signatures.is_empty(),
        "DSSE envelope has no signatures"
    );
    let sig_b64 = &bundle.dsse_envelope.signatures[0].sig;
    let sig_bytes = B64
        .decode(sig_b64)
        .context("Invalid base64 DSSE signature")?;

    // 1. Verify Rekor transparency log entry (pinned key + SET + body binding + Merkle proof).
    let (integrated_time, log_index) = verify_tlog_entry(
        &bundle.verification_material.tlog_entries,
        &payload_bytes,
        sig_b64,
        &leaf_der,
    )?;

    // 2. Verify Fulcio X.509 certificate chain at Rekor's signed integratedTime.
    verify_fulcio_chain(&leaf_der, integrated_time)?;

    // 3. Parse and strictly verify X.509 Fulcio OIDC extensions + SAN + extract SPKI EC point.
    let cert_info = parse_leaf_cert(&leaf_der)?;
    let expected_signer = expected.expected_signer_uri();
    let expected_repo = expected.expected_repo_uri();
    let expected_ref = expected.expected_ref();

    ensure!(
        cert_info.san_uris.iter().any(|u| u == &expected_signer),
        "Certificate SAN URI mismatch"
    );
    require_oid(
        &cert_info.oids,
        OID_FULCIO_ISSUER_V2,
        GITHUB_OIDC_ISSUER,
        "OIDC issuer",
    )?;
    require_oid(
        &cert_info.oids,
        OID_FULCIO_SIGNER_URI,
        &expected_signer,
        "signer URI (v2)",
    )?;
    require_oid(
        &cert_info.oids,
        OID_FULCIO_BUILD_SIGNER_URI,
        &expected_signer,
        "build signer URI",
    )?;
    require_oid(
        &cert_info.oids,
        OID_FULCIO_SOURCE_REPO_URI,
        &expected_repo,
        "source repository URI",
    )?;
    require_oid(
        &cert_info.oids,
        OID_FULCIO_SOURCE_REPO_REF,
        &expected_ref,
        "source repository ref",
    )?;
    require_oid(
        &cert_info.oids,
        OID_FULCIO_RUNNER_ENV,
        "github-hosted",
        "runner environment",
    )?;
    require_oid(
        &cert_info.oids,
        OID_FULCIO_BUILD_TRIGGER,
        "push",
        "build trigger",
    )?;
    require_oid(
        &cert_info.oids,
        OID_FULCIO_REPO_VISIBILITY,
        "public",
        "repository visibility",
    )?;

    // 4. Verify DSSE envelope PAE signature using verified Fulcio leaf certificate public key.
    let pae = dsse_pae(IN_TOTO_PAYLOAD_TYPE, &payload_bytes);
    let leaf_key =
        signature::UnparsedPublicKey::new(&signature::ECDSA_P256_SHA256_ASN1, &cert_info.ec_pubkey);
    leaf_key
        .verify(&pae, &sig_bytes)
        .map_err(|_| anyhow::anyhow!("DSSE signature verification failed"))?;

    // 5. Verify in-toto v1 SLSA provenance statement binds exact artifact name & SHA-256.
    let statement: InTotoStatement =
        serde_json::from_slice(&payload_bytes).context("Invalid in-toto statement JSON")?;
    ensure!(
        statement.statement_type == IN_TOTO_STATEMENT_V1,
        "Unexpected in-toto statement _type"
    );
    ensure!(
        statement.predicate_type == SLSA_PROVENANCE_V1,
        "Unexpected in-toto predicateType"
    );
    let expected_hex = hex_lower(&expected.asset_sha256);
    let asset_bound = statement.subject.iter().any(|s| {
        s.name == expected.asset_name
            && s.digest
                .get("sha256")
                .is_some_and(|d| d.eq_ignore_ascii_case(&expected_hex))
    });
    ensure!(
        asset_bound,
        "Attestation subject does not bind {} to sha256:{expected_hex}",
        expected.asset_name
    );
    if let Some(sums_digest) = expected.checksums_sha256 {
        let sums_hex = hex_lower(&sums_digest);
        let sums_bound = statement.subject.iter().any(|s| {
            s.name == crate::github::CHECKSUMS_ASSET_NAME
                && s.digest
                    .get("sha256")
                    .is_some_and(|d| d.eq_ignore_ascii_case(&sums_hex))
        });
        ensure!(
            sums_bound,
            "Attestation subject does not bind SHA256SUMS.txt to sha256:{sums_hex}"
        );
    }

    Ok(VerifiedProvenance {
        signer_uri: expected_signer,
        log_index,
        integrated_time,
    })
}

fn require_oid(
    oids: &BTreeMap<Vec<u8>, String>,
    oid: &[u8],
    expected: &str,
    label: &str,
) -> Result<()> {
    let actual = oids
        .get(oid)
        .with_context(|| format!("Fulcio certificate missing required extension: {label}"))?;
    ensure!(
        actual == expected,
        "Fulcio certificate {label} mismatch: expected {expected:?}, got {actual:?}"
    );
    Ok(())
}

fn verify_tlog_entry(
    entries: &[TlogEntry],
    payload_bytes: &[u8],
    sig_b64: &str,
    leaf_der: &[u8],
) -> Result<(i64, String)> {
    ensure!(!entries.is_empty(), "Bundle has no Rekor tlog entries");
    let payload_sha_hex = hex_lower(&Sha256::digest(payload_bytes));
    let mut last_err: Option<anyhow::Error> = None;

    for entry in entries {
        let res = (|| -> Result<(i64, String)> {
            ensure!(
                entry.kind_version.kind == "dsse" && entry.kind_version.version == "0.0.1",
                "Unsupported Rekor entry kind/version"
            );
            let log_key = REKOR_LOG_KEYS
                .iter()
                .find(|k| k.log_id_b64 == entry.log_id.key_id)
                .context("Rekor log ID is not in pinned Sigstore trusted root")?;
            let log_id_raw = B64
                .decode(&entry.log_id.key_id)
                .context("Invalid base64 logId")?;
            let integrated_time: i64 = entry
                .integrated_time
                .parse()
                .context("Invalid Rekor integratedTime")?;
            ensure!(integrated_time > 0, "Invalid Rekor integratedTime <= 0");
            let log_index_num: u64 = entry.log_index.parse().context("Invalid Rekor logIndex")?;

            // Verify Rekor Signed Entry Timestamp (SET) against pinned log public key.
            let promise = entry
                .inclusion_promise
                .as_ref()
                .context("Rekor entry missing inclusionPromise SET")?;
            let set_bytes = B64
                .decode(&promise.signed_entry_timestamp)
                .context("Invalid base64 signedEntryTimestamp")?;
            let canonical_set_payload = format!(
                "{{\"body\":\"{}\",\"integratedTime\":{integrated_time},\"logID\":\"{}\",\"logIndex\":{log_index_num}}}",
                entry.canonicalized_body,
                hex_lower(&log_id_raw)
            );
            verify_rekor_sig(log_key, canonical_set_payload.as_bytes(), &set_bytes)?;

            // Verify canonicalizedBody binds our exact DSSE payload hash, signature, and leaf cert.
            let body_bytes = B64
                .decode(&entry.canonicalized_body)
                .context("Invalid base64 Rekor canonicalizedBody")?;
            let body: RekorBody =
                serde_json::from_slice(&body_bytes).context("Invalid Rekor body JSON")?;
            ensure!(
                body.kind == "dsse" && body.api_version == "0.0.1",
                "Rekor body kind/apiVersion mismatch"
            );
            ensure!(
                body.spec
                    .payload_hash
                    .algorithm
                    .eq_ignore_ascii_case("sha256")
                    && body
                        .spec
                        .payload_hash
                        .value
                        .eq_ignore_ascii_case(&payload_sha_hex),
                "Rekor payloadHash does not match DSSE payload"
            );
            let sig_matched = body.spec.signatures.iter().any(|s| {
                if s.signature != sig_b64 {
                    return false;
                }
                B64.decode(&s.verifier)
                    .ok()
                    .and_then(|pem| pem_to_der(&pem))
                    .is_some_and(|der| der == leaf_der)
            });
            ensure!(
                sig_matched,
                "Rekor entry does not bind this DSSE signature and Fulcio certificate"
            );

            // Verify RFC 6962 Merkle inclusion proof when present.
            if let Some(proof) = &entry.inclusion_proof {
                verify_merkle_inclusion(&body_bytes, proof)?;
            }
            Ok((integrated_time, entry.log_index.clone()))
        })();
        match res {
            Ok(ok) => return Ok(ok),
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err.unwrap_or_else(|| anyhow::anyhow!("No valid Rekor tlog entry")))
}

fn verify_rekor_sig(
    log_key: &crate::sigstore_roots::RekorLogKey,
    msg: &[u8],
    sig: &[u8],
) -> Result<()> {
    let spki = B64
        .decode(log_key.spki_b64)
        .context("Invalid embedded Rekor SPKI")?;
    let raw_key = extract_spki_bit_string(&spki)?;
    let alg: &'static dyn signature::VerificationAlgorithm = match log_key.kind {
        TlogKeyKind::EcdsaP256Sha256 => &signature::ECDSA_P256_SHA256_ASN1,
        TlogKeyKind::Ed25519 => &signature::ED25519,
    };
    signature::UnparsedPublicKey::new(alg, &raw_key)
        .verify(msg, sig)
        .map_err(|_| anyhow::anyhow!("Rekor SET signature verification failed"))
}

fn verify_merkle_inclusion(leaf_bytes: &[u8], proof: &InclusionProof) -> Result<()> {
    let mut index: u64 = proof
        .log_index
        .parse()
        .context("Invalid Merkle proof logIndex")?;
    let mut tree_size: u64 = proof
        .tree_size
        .parse()
        .context("Invalid Merkle proof treeSize")?;
    ensure!(
        tree_size > 0 && index < tree_size,
        "Invalid Merkle proof bounds"
    );
    let expected_root = B64
        .decode(&proof.root_hash)
        .context("Invalid base64 Merkle rootHash")?;
    ensure!(
        expected_root.len() == 32,
        "Merkle rootHash must be 32 bytes"
    );

    let mut hash = {
        let mut h = Sha256::new();
        h.update([0x00]);
        h.update(leaf_bytes);
        let arr: [u8; 32] = h.finalize().into();
        arr
    };
    let mut last_node = tree_size - 1;
    let mut fn_idx = index;
    for sibling_b64 in &proof.hashes {
        let sibling = B64
            .decode(sibling_b64)
            .context("Invalid base64 Merkle sibling hash")?;
        ensure!(sibling.len() == 32, "Merkle sibling must be 32 bytes");
        if last_node == 0 {
            bail!("Merkle proof contains unexpected extra hashes");
        }
        let mut h = Sha256::new();
        h.update([0x01]);
        if (fn_idx & 1) == 1 || fn_idx == last_node {
            h.update(&sibling);
            h.update(hash);
            while (fn_idx & 1) == 0 && fn_idx != 0 {
                fn_idx >>= 1;
                last_node >>= 1;
            }
        } else {
            h.update(hash);
            h.update(&sibling);
        }
        hash = h.finalize().into();
        fn_idx >>= 1;
        last_node >>= 1;
        index >>= 1;
        tree_size = tree_size.div_ceil(2);
    }
    ensure!(
        hash[..] == expected_root[..],
        "Rekor Merkle inclusion proof failed"
    );
    let _ = (index, tree_size);
    Ok(())
}

fn verify_fulcio_chain(leaf_der: &[u8], integrated_time: i64) -> Result<()> {
    let root_der = B64
        .decode(FULCIO_ROOT_2022_B64)
        .context("Invalid embedded Fulcio root CA")?;
    let inter_der = B64
        .decode(FULCIO_INTERMEDIATE_2022_B64)
        .context("Invalid embedded Fulcio intermediate CA")?;

    let root_cert = CertificateDer::from(root_der.as_slice());
    let anchor: TrustAnchor<'_> =
        anchor_from_trusted_cert(&root_cert).context("Invalid Fulcio trust anchor")?;
    let anchors = [anchor];
    let intermediates = [CertificateDer::from(inter_der.as_slice())];
    let leaf_cert = CertificateDer::from(leaf_der);
    let ee = EndEntityCert::try_from(&leaf_cert).context("Invalid Fulcio leaf certificate")?;
    let time = UnixTime::since_unix_epoch(Duration::from_secs(integrated_time as u64));

    let algs: &[&dyn rustls_pki_types::SignatureVerificationAlgorithm] = &[
        webpki::ring::ECDSA_P256_SHA256,
        webpki::ring::ECDSA_P256_SHA384,
        webpki::ring::ECDSA_P384_SHA256,
        webpki::ring::ECDSA_P384_SHA384,
    ];
    ee.verify_for_usage(
        algs,
        &anchors,
        &intermediates,
        time,
        KeyUsage::required(EKU_CODE_SIGNING),
        None,
        None,
    )
    .map_err(|e| anyhow::anyhow!("Fulcio X.509 certificate chain verification failed: {e}"))?;
    Ok(())
}

fn dsse_pae(payload_type: &str, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(32 + payload_type.len() + payload.len());
    out.extend_from_slice(b"DSSEv1 ");
    out.extend_from_slice(payload_type.len().to_string().as_bytes());
    out.push(b' ');
    out.extend_from_slice(payload_type.as_bytes());
    out.push(b' ');
    out.extend_from_slice(payload.len().to_string().as_bytes());
    out.push(b' ');
    out.extend_from_slice(payload);
    out
}

fn pem_to_der(pem: &[u8]) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(pem).ok()?;
    let b64: String = text
        .lines()
        .filter(|l| !l.starts_with("-----") && !l.trim().is_empty())
        .map(str::trim)
        .collect();
    B64.decode(b64).ok()
}

// ---------------------------------------------------------------------------
// Strict, bounds-checked ASN.1 DER parser (zero unsafe, minimal scope)
// ---------------------------------------------------------------------------

struct DerItem<'a> {
    tag: u8,
    value: &'a [u8],
    rest: &'a [u8],
}

fn read_der(input: &[u8]) -> Result<DerItem<'_>> {
    ensure!(input.len() >= 2, "Truncated DER element");
    let tag = input[0];
    let first_len = input[1];
    let (len, header_len) = if first_len & 0x80 == 0 {
        (first_len as usize, 2)
    } else {
        let count = (first_len & 0x7f) as usize;
        ensure!(
            count > 0 && count <= 4 && input.len() >= 2 + count,
            "Invalid DER length encoding"
        );
        let mut val = 0usize;
        for &b in &input[2..2 + count] {
            val = val
                .checked_shl(8)
                .and_then(|v| v.checked_add(b as usize))
                .context("DER length overflow")?;
        }
        (val, 2 + count)
    };
    let end = header_len.checked_add(len).context("DER slice overflow")?;
    ensure!(end <= input.len(), "DER element exceeds buffer bounds");
    Ok(DerItem {
        tag,
        value: &input[header_len..end],
        rest: &input[end..],
    })
}

fn extract_spki_bit_string(spki_der: &[u8]) -> Result<Vec<u8>> {
    let seq = read_der(spki_der)?;
    ensure!(seq.tag == 0x30, "SPKI is not a SEQUENCE");
    let alg = read_der(seq.value)?;
    ensure!(alg.tag == 0x30, "SPKI algorithm is not a SEQUENCE");
    let bits = read_der(alg.rest)?;
    ensure!(
        bits.tag == 0x03 && !bits.value.is_empty(),
        "SPKI missing BIT STRING"
    );
    ensure!(bits.value[0] == 0, "SPKI BIT STRING has unused bits");
    Ok(bits.value[1..].to_vec())
}

struct ParsedLeafCert {
    ec_pubkey: Vec<u8>,
    san_uris: Vec<String>,
    oids: BTreeMap<Vec<u8>, String>,
}

fn parse_leaf_cert(der: &[u8]) -> Result<ParsedLeafCert> {
    let cert = read_der(der)?;
    ensure!(cert.tag == 0x30, "Certificate is not a SEQUENCE");
    let tbs = read_der(cert.value)?;
    ensure!(tbs.tag == 0x30, "TBSCertificate is not a SEQUENCE");
    let mut cur = tbs.value;

    // Optional [0] version
    if !cur.is_empty() && cur[0] == 0xA0 {
        cur = read_der(cur)?.rest;
    }
    // serialNumber, signature, issuer, validity, subject
    for _ in 0..5 {
        cur = read_der(cur)?.rest;
    }
    // subjectPublicKeyInfo
    let spki = read_der(cur)?;
    ensure!(spki.tag == 0x30, "Missing TBSCertificate SPKI");
    let spki_alg = read_der(spki.value)?;
    let spki_bits = read_der(spki_alg.rest)?;
    ensure!(
        spki_bits.tag == 0x03 && spki_bits.value.len() >= 2 && spki_bits.value[0] == 0,
        "Invalid leaf SPKI BIT STRING"
    );
    let ec_pubkey = spki_bits.value[1..].to_vec();
    cur = spki.rest;

    // Scan remaining fields for [3] EXPLICIT extensions
    let mut san_uris = Vec::new();
    let mut oids = BTreeMap::new();
    while !cur.is_empty() {
        let item = read_der(cur)?;
        cur = item.rest;
        if item.tag == 0xA3 {
            let exts_seq = read_der(item.value)?;
            ensure!(exts_seq.tag == 0x30, "Extensions is not a SEQUENCE");
            let mut ext_cur = exts_seq.value;
            while !ext_cur.is_empty() {
                let ext = read_der(ext_cur)?;
                ext_cur = ext.rest;
                ensure!(ext.tag == 0x30, "Extension is not a SEQUENCE");
                let oid_item = read_der(ext.value)?;
                ensure!(oid_item.tag == 0x06, "Extension OID mismatch");
                let mut f = oid_item.rest;
                // Optional critical BOOLEAN
                if !f.is_empty() && f[0] == 0x01 {
                    f = read_der(f)?.rest;
                }
                let val_item = read_der(f)?;
                ensure!(
                    val_item.tag == 0x04,
                    "Extension extnValue must be OCTET STRING"
                );

                if oid_item.value == OID_SAN {
                    parse_san_uris(val_item.value, &mut san_uris)?;
                } else if oid_item
                    .value
                    .starts_with(&[43, 6, 1, 4, 1, 131, 191, 48, 1])
                {
                    // Fulcio OIDs v2 wrap UTF8String (0x0C) inside the OCTET STRING.
                    if let Ok(inner) = read_der(val_item.value)
                        && inner.tag == 0x0C
                        && let Ok(s) = std::str::from_utf8(inner.value)
                    {
                        oids.insert(oid_item.value.to_vec(), s.to_owned());
                    } else if let Ok(s) = std::str::from_utf8(val_item.value) {
                        oids.insert(oid_item.value.to_vec(), s.to_owned());
                    }
                }
            }
        }
    }
    Ok(ParsedLeafCert {
        ec_pubkey,
        san_uris,
        oids,
    })
}

fn parse_san_uris(san_der: &[u8], out: &mut Vec<String>) -> Result<()> {
    let seq = read_der(san_der)?;
    ensure!(seq.tag == 0x30, "SAN is not a SEQUENCE");
    let mut cur = seq.value;
    while !cur.is_empty() {
        let gn = read_der(cur)?;
        cur = gn.rest;
        // GeneralName uniformResourceIdentifier [6] IMPLICIT IA5String
        if gn.tag == 0x86
            && let Ok(uri) = std::str::from_utf8(gn.value)
        {
            out.push(uri.to_owned());
        }
    }
    Ok(())
}
