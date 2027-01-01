# ClipX Distribution Security

The procedure below applies to the x86_64 installers for Linux and Windows. The tools used in the distribution are pinned to specific versions. All downloads must undergo SHA-256 verification before extraction, execution, or inclusion in the installers.

## Versions and Provenance

| Tool | Version or artifact | Checksum source |
| --- | --- | --- |
| yt-dlp | 2026.12.12 | [Official SHA2-256SUMS](https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/SHA2-256SUMS) |
| FFmpeg and FFprobe | N-129410-g7deb6639f9, static GPL, autobuild-2026-11-30-12-45 | [Official checksums.sha256](https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/autobuild-2026-11-30-12-45/checksums.sha256) |
| Deno | v2.9.10 | [Linux](https://github.com/denoland/deno/releases/download/v2.9.10/deno-x86_64-unknown-linux-gnu.zip.sha256sum), [Windows](https://github.com/denoland/deno/releases/download/v2.9.10/deno-x86_64-pc-windows-msvc.zip.sha256sum) |
| AppImageTool | 1.9.1 | [Official release metadata](https://api.github.com/repos/AppImage/appimagetool/releases/tags/1.9.1), `assets[].digest` field |
| Type 2 AppImage runtime | 20251108 | [Official release metadata](https://api.github.com/repos/AppImage/type2-runtime/releases/tags/20251108), `assets[].digest` field |

On 23 December 2026, all eight artifacts were downloaded from the releases listed above, and their SHA-256 hashes were computed locally and compared against the digests provided by the official GitHub API. The checksums published separately by yt-dlp, FFmpeg, and Deno also matched. The hashes of the Linux executables extracted from previously verified archives were computed locally and recorded in [tools.sha256](../../packaging/linux/tools.sha256). During Part 2, an incomplete transcription of the Windows Deno digest in the workflow was corrected. The correct value, confirmed against the downloaded ZIP and the official checksum, is `a450f28de01bcad49005eb4a1963883e871c19a0a1f642292882e5d079f3482d`.

The monthly FFmpeg build preserves the static GPL variant used by the project. The provider's [retention policy](https://github.com/FFmpeg-Builds/FFmpeg-Builds#release-retention-policy) retains the last build of each month for two years and the 14 most recent daily builds. Update to another verified monthly snapshot before the retention period expires. If an artifact disappears or changes, the build will fail.

## Secure Tool Updates

1. Select a version published by the official project. For FFmpeg, select a retained monthly snapshot with static GPL packages for Linux and Windows corresponding to the same revision. Review the changes and platform requirements.
2. Obtain the official checksum for each file and verify the published signature, when available, using the official key whose identity has been verified beforehand. When only a digest is available through the Releases API, look up the release by tag, identify the exact asset name, and record the SHA-256 digest. Download the files from that release and compute their hashes independently. Abort the update if any mismatch is detected.
3. Update the versioned URLs in [release.yml](../../.github/workflows/release.yml), the filenames, and their corresponding SHA-256 hashes in [downloads.sha256](../../packaging/linux/downloads.sha256) and the Windows `Get-VerifiedDownload` calls together. Also update [external-components.json](../../packaging/external-components.json), which records the origin and version of the tools included in the SBOM. Check the FFmpeg extraction directories. When replacing the distributed yt-dlp executable, also update the bundled EJS version in the inventory based on the official package, and replace the signed fixtures `crates/media/clipx-downloader/tests/fixtures/SHA2-256SUMS{,.sig}` with those from the pinned release, verified using the official key. The Rust test requires the signed hashes of both executables to match the pinned distribution hashes.
4. Extract the Linux archives only after verifying the downloads, place the four executables in `target/tools` with their final filenames, and regenerate the executable manifest:

   ```bash
   (cd target/tools && sha256sum yt-dlp ffmpeg ffprobe deno) > packaging/linux/tools.sha256
   ```

5. To update AppImageTool or the runtime, change the URL and its corresponding SHA-256 hash together in [build-appimage.sh](../../packaging/linux/build-appimage.sh). The runtime is passed explicitly through `--runtime-file` to prevent an implicit download. Local files in `target/` and any supplied `APPIMAGETOOL` must also match the pinned hash. If the local cache contains an outdated or incomplete file, remove that file and rerun the build after verifying its origin.
6. Review the changes in a single commit, retaining references to the sources of the new checksums. Run the tests described below and validate the installers on both operating systems before publishing.

### Validation

- `cargo test --workspace --locked` and `cargo clippy --workspace --all-targets --locked -- -D warnings`.
- `actionlint` and `bash -n packaging/linux/build-appimage.sh scripts/package.sh`.
- Run `PATH="$PWD/target/tools:$PATH" bash scripts/smoke.sh` to test downloads and resumption using the verified tools.
- Package the application with `./packaging/linux/build-appimage.sh target/tools` and run the AppImage to verify that it works. Also test the rejection of a modified copy of one of the binaries and of AppImageTool.
- Manually trigger the Release workflow on a branch to produce the installers and the `release-checksums` artifact. Verify that the Windows installer and the AppImage run in x86_64 environments. Automatic publication requires a push of a `v*` tag. A manual run on a branch or tag generates the artifacts and attestations without publishing them.

## GitHub Actions and Publishing

Action references are pinned to full SHAs. When updating them, verify the revision in the Action's official repository, review the changes since the previous revision, and update the SHA and its comment together. Rust installation continues to explicitly select the stable channel. Distribution builds use `cargo build --release --locked` and run on fresh runners without restoring the CI build cache. The build receives read-only access to repository contents. The checksum job requires no repository token permissions; the publishing and recovery jobs receive contents write permissions only for their respective uploads.

The checksum job produces `SHA256SUMS.txt` from the two installers and the two CycloneDX SBOMs, including in manual builds. The attestation job verifies the manifest and records provenance for all five files using `actions/attest` pinned to a full SHA. Only this job receives `id-token: write` and `attestations: write`. The publishing job verifies all five files, the workflow identity, and the tag's commit before creating the release; the `--verify-tag` option requires the tag to already exist. Automatic release publication occurs exclusively on tag pushes. When preparing a new version, update the installer and SBOM filenames and the version/release notes in the distribution-related locations along with the Cargo version. [Official artifact attestations documentation](https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations).

### Recovering Assets for an Existing Release

The [Update Release Assets](../../.github/workflows/update-release-assets.yml) workflow runs on the default branch and accepts only successful completed runs of `release.yml`, identified by workflow ID, path, and repository, triggered by a push or manual dispatch. The supplied tag is resolved through the GitHub Git API, including annotated tags, and the commit must be identical to the run's `head_sha`. Cryptographic verification requires the literal ref `refs/tags/<tag>`, the commit, and the signing workflow, including its digest. The certificate's signed runInvocationURI extension must point to the selected run ID and an attempt of that run (earlier attempts of the same run are accepted to support reruns). Therefore, a branch with the same name as the tag is not sufficient. Each artifact is selected by run ID, with verification of its source metadata (repository, tag, and commit) and the SHA-256 digest of the ZIP returned by the API before extraction. The script verifies the exact ZIP entries, all expected files, and the manifest before uploading. A manual run on an existing tag allows files to be rebuilt for recovery without attempting to create another release.

The normal upload process adds only missing files and skips files with identical digests. If any files differ, the workflow aborts before modifying any asset unless the maintainer explicitly selects `replace_existing`. In that case, only differing files that have passed all checks may be replaced individually. Immutable releases reject all modifications, and files whose previous digest is unavailable are also rejected. The manifest is uploaded alongside the verified set of files; updates to multiple assets through the GitHub API are not atomic, and a failure during replacement may require repeating the recovery process. Tag-based concurrency serializes publishing and recovery across both workflows; the tag is queried again before each upload. Release tags must remain protected against movement or deletion by repository maintainers.

### Verification by Users

For releases produced after these hardening measures, install the GitHub CLI and authenticate if necessary. Use the tag of the release you downloaded. The example uses the upcoming v26.3 release; run it once that version has been published.

Linux:

```bash
tag=v26.3
repo=vegecederi/ClipX
commit=$(gh api "repos/$repo/commits/$tag" --jq .sha)
file="ClipX-${tag#v}-linux-x86_64.AppImage"

gh attestation verify "$file" --repo "$repo" \
  --signer-workflow "$repo/.github/workflows/release.yml" \
  --source-ref "refs/tags/$tag" --source-digest "$commit" \
  --signer-digest "$commit" --deny-self-hosted-runners
sha256sum --check --strict --ignore-missing SHA256SUMS.txt
```

Windows (PowerShell):

```powershell
$tag = 'v26.3'
$repo = 'vegecederi/ClipX'
$commit = gh api "repos/$repo/commits/$tag" --jq .sha
$file = "ClipX-$($tag.Substring(1))-windows-x64-setup.exe"
gh attestation verify $file --repo $repo --signer-workflow "$repo/.github/workflows/release.yml" --source-ref "refs/tags/$tag" --source-digest $commit --signer-digest $commit --deny-self-hosted-runners
if ($LASTEXITCODE -ne 0) { throw 'Provenance verification failed' }
$line = @(Get-Content SHA256SUMS.txt | Where-Object { $_ -match "^[a-fA-F0-9]{64}  $([regex]::Escape($file))$" })
if ($line.Count -ne 1) { throw 'Expected checksum is missing or duplicated' }
$expected = $line[0].Substring(0, 64)
if ((Get-FileHash -Algorithm SHA256 -LiteralPath $file).Hash -ne $expected) { throw 'SHA-256 mismatch' }
```

To verify all files at once on Linux, place both installers, both SBOMs, and the manifest in the same directory and run `sha256sum --check --strict SHA256SUMS.txt`. The manifest and SBOMs can also be verified using the same `gh attestation verify` command with the corresponding filename. Ensure that both the SHA-256 hash and the attestation are valid before installing. Earlier releases did not receive these attestations retroactively. [GitHub CLI manual](https://cli.github.com/manual/gh_attestation_verify).

## CycloneDX Inventory

Each build generates its own CycloneDX 1.6 SBOM in JSON format using [generate-sbom.py](../../scripts/generate-sbom.py), after creating its installer. The SHA-256 hash of the final installer is recorded in the main component. Rust dependencies are obtained through `cargo metadata --locked --filter-platform`, traversing normal and build dependency edges starting from clipx-app while excluding development-only edges. Registry crates are assigned Cargo PURLs and SHA-256 hashes of their source archives as specified in the lockfile. The inventory represents the resolved dependency graph for the platform, including build dependencies, rather than a symbol-level analysis of the optimized binary.

The distributed external executables (yt-dlp, FFmpeg, FFprobe, Deno, and, on Linux, the AppImage runtime) are listed separately with `clipx:component-kind=external-binary`, their version, the SHA-256 hash of the prepared executable, and a reference to the official download with the original file's digest. The runtime is recorded using the hash of the input file used by AppImageTool, which adds metadata during packaging. AppImageTool and cargo-deny are build tools rather than distributed components. Since Part 3, the yt-dlp-ejs 0.9.0 library has also been inventoried as a dependency of yt-dlp 2026.12.12. Its contents are covered by the digest of the official executable, and the generator confirms on each native runner that the local library has the expected version. The composition is explicitly marked as incomplete because, in this process, the external binaries do not provide an inventory of all their internal dependencies; an exhaustive inventory of the toolchain, system libraries, or Inno Setup installer engine is not produced either.

The files are named `ClipX-<version>-windows-x64.cdx.json` and `ClipX-<version>-linux-x86_64.cdx.json`. For local validation of a platform without a native installer, the generator explicitly accepts `--inventory-only` with `-` as the installer path. This inventory records the absence of the installer and omits its hash; the distribution workflow still requires the actual installer. The project uses Python from the runner image and its standard library for generation, without introducing new Rust packages.

## Automated Rust Dependency Auditing

CI runs [dependency-audit.sh](../../scripts/dependency-audit.sh), which downloads cargo-deny 0.22.3 for Linux x86_64, verifies the published SHA-256 hash before extraction, and runs `cargo-deny --locked check advisories bans sources`. The [deny.toml](../../deny.toml) policy includes the Linux GNU and Windows MSVC targets, queries RustSec on every run, and blocks known vulnerabilities, yanked crates, unsoundness advisories, and unauthorized third-party sources. Only crates.io is authorized as a registry, and no Git sources are authorized. Duplicate versions and wildcard dependencies (including internal workspace paths) are reported as warnings. Dependency updates must undergo a Cargo.lock review. [Official cargo-deny configuration documentation](https://embarkstudios.github.io/cargo-deny/checks/index.html).

### Initial Audit Results (23 December 2026)

- `bans: ok`, with warnings for duplicates and internal path dependencies; `sources: ok`.
- `advisories: FAILED`. cargo-deny found [RUSTSEC-2026-0459 / CVE-2026-119375](https://rustsec.org/advisories/RUSTSEC-2026-0459.html) in `libsqlite3-sys 0.30.1`, included by `rusqlite 0.32.1` with bundled SQLite, through clipx-storage. The advisory reports potential local memory disclosure when opening certain manipulated SQLite/WAL pairs. The patched crate version specified by RustSec is 0.39.0 or later. At that time, CI flagged the issue as an error and no exception was created. The fix and subsequent validation are described in Part 3 below.
- This finding is confirmed in the current Rust dependency graph, but the specific list from the external audit is still required to map the components reported in that review.

## Cargo.lock Investigation

The distribution scripts in the v26.1-alpha and v26.2 tags already used `cargo build --release --locked`. During Parts 1 and 2, Cargo.lock was identical to the one in v26.2 (SHA-256 `2c6441abde3b6396d2e05d55cc61f7a0362d2c351156b5697bffa5043b2d7c8e`). The application's dependency trees for Linux and Windows were resolved using `cargo tree --locked --target <triple> -p clipx-app`.

The lockfile covers crate resolution for the ClipX workspace. The installers also include precompiled external executables with their own dependency trees. For example, [Deno v2.9.10's Cargo.lock](https://github.com/denoland/deno/blob/v2.9.10/Cargo.lock) contains name/version pairs such as `deno_core 0.415.0`, `deno_runtime 0.270.0`, and `v8 158.0.0`, which are absent from the ClipX lockfile. The comparison identified 770 name/version pairs present in Deno's lockfile and absent from ClipX's. This set includes development and platform dependencies, making it larger than the actual composition of any single executable.

FFmpeg and FFprobe include native libraries from the GPL build, yt-dlp includes dependencies from its own packaging process, and the AppImage includes an ELF runtime. System libraries and Rust toolchain components also fall outside the workspace's crate resolution. Therefore, the presence of additional components in the distribution can be explained by the packaging process and does not, by itself, demonstrate a divergent Cargo dependency resolution.

The v26.2 release was built by run [51318064979](https://github.com/vegecederi/ClipX/actions/runs/51318064979), at commit 8ef1439. The specific list of components and versions detected by the external audit will be required to accurately attribute each occurrence to a binary or to the Rust application. The history and lockfile comparison demonstrate a possible origin but do not confirm the origin of each audit finding.

The documented installer checksums apply to the versions initially distributed. Part 3 adds independent authentication for subsequent yt-dlp updates.

## Part 2 Validation (23 December 2026)

- Provenance policy tests: 13 passed, including rejection of mismatched commits, tags, repositories, and workflows, unsuccessful runs, certificates from a different run, future attempts, modified ZIPs, unexpected paths, tampered manifests, and unauthorized replacements. Actual metadata from the historical v26.2 run (51318064979) was queried in read-only mode; CI run 51327923054 and Release run 51053154286 were rejected. The correct historical run, which lacks the new checksum artifact, is also rejected for recovery. The actual ZIP of the historical Linux artifact (ID 17656597160) was downloaded in read-only mode through the Artifacts API, and its SHA-256 hash matched the official digest, confirming the verification format used by the script.
- The Linux SBOM was generated using the actual validation AppImage and the verified binaries (603 Rust components and 5 external binaries, in addition to the main component). A test Windows SBOM was generated using the actual verified Windows tools and a synthetic installer (508 Rust components and 4 external binaries, in addition to the main component). Both were validated against the official [CycloneDX 1.6](https://github.com/CycloneDX/specification/tree/1.6/schema) JSON schema, including the consistency of dependency references.
- Generation and verification of SHA256SUMS.txt covering four files were tested using test files. A tampered SBOM was rejected before the attestation stage.
- Cargo test: 54 tests passed, 3 ignored. Local smoke tests with pinned tools: 2 tests passed, including resumption. Cargo fmt, Clippy, actionlint, and bash -n passed. The cargo-deny scan produced the error documented above; the sources and bans checks passed.
- Issuing and querying attestations through the new pipeline requires an actual GitHub Actions run. Native Windows compilation and installation also require a Windows runner. The local tests did not publish a release, create a tag, or push any changes. The Cargo version remains 26.2.0 until the next release is prepared.


## Part 3 — SQLite Fix and Authenticated Updates

### SQLite

The [RUSTSEC-2026-0459 advisory](https://rustsec.org/advisories/RUSTSEC-2026-0459.html) (CVE-2026-119375) lists libsqlite3-sys versions from 0.6.0 through 0.38.2 as affected when the vulnerable SQLite version is compiled from the bundled source. The fix is available starting with 0.39.0 (SQLite 3.54.0). The issue may allow memory disclosure when certain manipulated database/WAL pairs are opened.

ClipX updated rusqlite from 0.32.1 to 0.41.1, retaining the bundled feature. The version pinned in Cargo.lock is libsqlite3-sys 0.39.1 (SQLite 3.54.1). The cargo-deny scan once again reported advisories, bans, and sources as OK, with no exceptions or ignored advisories. SQLite is still compiled into the application on both platforms. The jobs table and the JSON format of its records were neither migrated nor discarded.

The history-v26.2.sqlite and history-v26.2.sqlite-wal fixtures in crates/core/clipx-storage/tests/fixtures were generated using SQLite 3.46.0 compiled by the previous version of libsqlite3-sys. They contain only synthetic video, audio, and playlist records, including a committed playlist record in the WAL that has not yet been checkpointed. The test opens the database and WAL using the current Store, verifies recovery of the interrupted download, the library, and hidden history, writes a new record, and reopens the database with PRAGMA integrity_check.

### yt-dlp Updater

The existing update button uses [ytdlp_update.rs](../../crates/media/clipx-downloader/src/ytdlp_update.rs). It identifies the origin and variant of the current executable, preserves the official stable/nightly/master channels, and respects system-managed installations. Latest-release discovery uses the channel's official HTTPS redirect, requires a valid version tag within the same repository, and rejects downgrades.

After discovering a new version, the updater downloads SHA2-256SUMS and SHA2-256SUMS.sig from URLs containing the explicit version, with mandatory TLS, request size limits, and timeouts. The OpenPGP signature is verified by rPGP in Rust using the pinned public key embedded in the ClipX executable. The pinned fingerprint is:

```
AC0CBBE6848D6A873464AF4E57CF65933B5A7581
```

The key was obtained from the [public.key file of the official 2026.12.12 release](https://github.com/yt-dlp/yt-dlp/blob/2026.12.12/public.key). The signatures of the official 2026.12.06 and 2026.12.12 manifests were also verified independently using gpgv. The normal update process does not depend on GnuPG being installed on the user's machine. The trusted key is not downloaded during an update. Any future key rotation requires independent identity verification and code review, with updates to the fingerprint and signed fixtures.

Only after verifying the signature does the updater select the exact SHA-256 hash for the official variant and download the executable to a unique temporary file in the destination directory. Before execution, the download's hash must match the signed manifest. The authenticated candidate is checked for its version, origin, variant, EJS availability, and successful execution of --version. After another hash check, the executable is replaced by an atomic rename on the same volume. Any failure leaves the previous executable intact and removes the temporary file. Concurrent updates within the same application instance are rejected while a previous update is in progress.

Standard installations with a binary bundled in ClipX use a per-user override in the local data directory, at clipx/tool-updates/<ClipX version>/yt-dlp (or yt-dlp.exe). This allows updates for read-only mounted AppImages and Windows installations in Program Files without modifying the installer or requiring administrative privileges. The original bundled binary remains available, and the override is separated by application version. Custom paths continue to take precedence and may be updated in place when they point to writable official standalone variants. Verification is performed at update time; the user's local directory and configured paths remain subject to operating system permissions.

### Local EJS Components

The official PyInstaller releases of yt-dlp already include the yt-dlp-ejs package. The pinned 2026.12.12 version incorporates EJS 0.9.0, as documented in the [official pyproject.toml](https://github.com/yt-dlp/yt-dlp/blob/2026.12.12/pyproject.toml) and the diagnostics of the verified binary. The [official EJS guide](https://github.com/yt-dlp/yt-dlp/wiki/EJS) confirms that standalone executables already include the scripts. Therefore, the ClipX installers and their authenticated overrides use --no-remote-components while retaining --js-runtimes and the distributed Deno executable. The executable's SHA-256 hash and the release signature cover the embedded scripts; there is no need to download a separate EJS package or modify the normal YouTube and YouTube Music integration.

For external installations selected by the user or resolved through PATH, the ejs:github fallback was retained because some system or PyPI packages do not include local EJS. The upstream 2026.12.12 code selects the compatible EJS version and verifies the expected SHA3-512 hashes of known scripts, including remote and cached scripts, as implemented in its [EJS provider](https://github.com/yt-dlp/yt-dlp/blob/2026.12.12/yt_dlp/extractor/youtube/jsc/_builtin/ejs.py). To maximize control over provenance, use the executables distributed by ClipX or an official yt-dlp executable with local EJS. The components and guarantees of external installations depend on the version installed by the user.

### Part 3 Validation

- Targeted Cargo.lock update: rusqlite 0.41.1, libsqlite3-sys 0.39.1, and hashlink 0.12.3; rPGP 0.23.1 with default features disabled and OpenPGP verification dependencies. No exceptions were added to cargo-deny. The auditor confirmed advisories ok, bans ok, and sources ok.
- Signature tests include the original manifest bytes and the official yt-dlp 2026.12.12 signature, comparison against the pinned hashes in the Windows and Linux inventory, and rejection of tampered signatures/manifests and modified candidates. The live test updated a disposable copy of the official 2026.12.06 executable to 2026.12.12 and verified EJS and the version after replacement.
- Cargo test --workspace --locked: 58 tests passed and 5 tests were marked as ignored because they depend on a local server or the network. The legacy database recovery test with WAL and PRAGMA integrity_check successfully verified both read and write operations.
- Live tests with yt-dlp 2026.12.12 and Deno 2.9.10, without allowing remote EJS downloads: metadata extraction from YouTube and YouTube Music, download of a 5-second excerpt from a Creative Commons video, conversion to MP3 through the YouTube Music domain, download of two excerpts from a playlist of open films, and an excerpt from Elephants Dream on the Internet Archive. The test files were validated using FFprobe. The ignored Rust test archive_media, which downloads the entire film, was stopped after 180 seconds with a partial download; metadata retrieval and the short download of the same item passed.
- The Part 2 provenance tests continue to pass (13 cases), and actionlint validated all workflows. The signed files and SQLite fixtures are marked to preserve their exact bytes during Git checkout.
- The final Clippy and Rustfmt checks and the new cargo test --workspace --locked run passed. All three ClipX smoke tests passed, including complete playlists, item selection, audio/video, DASH, and download resumption at offset 523264.
- The local AppImage was rebuilt using cargo build --release --locked, with verification of the binaries and the pinned AppImageTool/runtime, successful compression, and a successful --appimage-extract-and-run --version execution. Validation file: dist/ClipX-security-part3-validation.AppImage, SHA-256 3b8d892a27720e40ffba8618c67d5103fcdb284db75f98a9f14aa0d5106b01ff. The AppImage grew from 237,787,640 to 238,807,544 bytes on this host, an increase of approximately 1 MB.
- Actual Linux SBOM target/security-part3/ClipX-linux.cdx.json (692 Rust components, 5 external binaries, 1 EJS library, in addition to the main component); the installer SHA-256 hash recorded in the SBOM was checked against the final file. Windows inventory target/security-part3/ClipX-windows-inventory.cdx.json (600 Rust components, 4 external binaries, 1 EJS library, in addition to the main component), validated using the official Windows files. The Windows inventory does not record an installer hash because the installer was not compiled on the Linux host. Both passed CycloneDX 1.6 schema and dependency graph reference validation. They include rusqlite 0.41.1, libsqlite3-sys 0.39.1, pgp 0.23.1, and yt-dlp-ejs 0.9.0.
- Native Windows build/installation and hosted attestation execution remain pending a GitHub Actions runner. No release was published, no tag was created, and no push was performed. The application remains at version 26.2.0 in preparation for v26.3.
