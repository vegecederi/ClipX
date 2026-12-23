#!/usr/bin/env python3
"""Verify release provenance and recover assets from a successful tagged build."""
import argparse
import hashlib
import json
import re
import shutil
import subprocess
import tempfile
import zipfile
from pathlib import Path
from urllib.parse import quote

WORKFLOW = ".github/workflows/release.yml"


def gh(*args):
    return subprocess.check_output(["gh", *args])


def api(repository, endpoint):
    return json.loads(gh("api", f"repos/{repository}/{endpoint}"))


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def require(condition, message):
    if not condition:
        raise ValueError(message)


def release_names(tag):
    require(re.fullmatch(r"v[0-9][0-9A-Za-z._-]*", tag), "Invalid release tag")
    version = tag[1:]
    return [
        f"ClipX-{version}-windows-x64-setup.exe",
        f"ClipX-{version}-linux-x86_64.AppImage",
        f"ClipX-{version}-windows-x64.cdx.json",
        f"ClipX-{version}-linux-x86_64.cdx.json",
        "SHA256SUMS.txt",
    ]


def tag_commit(repository, tag):
    release_names(tag)
    reference = api(repository, f"git/ref/tags/{quote(tag, safe='')}")
    require(reference["ref"] == f"refs/tags/{tag}", "Tag reference mismatch")
    obj = reference["object"]
    seen = set()
    while obj["type"] == "tag":
        sha = obj["sha"]
        require(sha not in seen, "Cyclic annotated tag")
        seen.add(sha)
        obj = api(repository, f"git/tags/{sha}")["object"]
    require(obj["type"] == "commit" and re.fullmatch(r"[a-f0-9]{40}", obj["sha"]),
            "Tag must point to a commit")
    return obj["sha"]


def validate_run(run, workflow, repository, tag, commit, run_id):
    require(workflow["path"] == WORKFLOW, "Unexpected release workflow path")
    require(str(run["id"]) == run_id and run["workflow_id"] == workflow["id"]
            and run["path"] == WORKFLOW, "Run is not from release.yml")
    require(run["repository"]["full_name"] == repository
            and run["head_repository"]["full_name"] == repository, "Run repository mismatch")
    require(run["event"] in ("push", "workflow_dispatch"), "Unexpected workflow event")
    require(run["status"] == "completed" and run["conclusion"] == "success", "Run did not succeed")
    require(run["head_sha"] == commit and run["head_branch"] == tag, "Run commit or tag mismatch")


def verify_files(repository, tag, commit, directory, run_id, run_attempt):
    names = release_names(tag)
    require(tag_commit(repository, tag) == commit, "Tag no longer points to the build commit")
    require({p.name for p in directory.iterdir()} == set(names), "Unexpected or missing release files")
    # Match the exact expected names and digests without trusting paths from the manifest.
    expected = "".join(f"{digest(directory / name)}  {name}\n" for name in names[:-1])
    require((directory / names[-1]).read_bytes() == expected.encode(), "SHA256SUMS.txt mismatch")
    invocation_pattern = re.compile(
        re.escape(f"https://github.com/{repository}/actions/runs/{run_id}/attempts/") + r"([1-9][0-9]*)"
    )
    for name in names:
        results = json.loads(gh(
            "attestation", "verify", str(directory / name), "--repo", repository,
            "--signer-workflow", f"{repository}/{WORKFLOW}",
            "--source-ref", f"refs/tags/{tag}", "--source-digest", commit,
            "--signer-digest", commit, "--deny-self-hosted-runners", "--format", "json",
        ))
        # This is the signed certificate extension, not the workflow-controlled predicate.
        invocations = [
            invocation_pattern.fullmatch(
                result["verificationResult"]["signature"]["certificate"].get("runInvocationURI", "")
            )
            for result in results
        ]
        require(any(match and int(match.group(1)) <= run_attempt for match in invocations),
                f"No verified attestation for the selected workflow run: {name}")
        print(f"{name}: checksum and signed provenance verified for run {run_id}")
    require(tag_commit(repository, tag) == commit, "Tag moved during attestation verification")


def plan_upload(names, existing, directory, replace_existing, immutable):
    by_name = {asset["name"]: asset for asset in existing}
    plan = []
    for name in names:
        asset = by_name.get(name)
        if asset is None:
            require(not immutable, "Release is immutable")
            plan.append((name, False))
        elif asset.get("digest") == f"sha256:{digest(directory / name)}":
            print(f"{name}: already present with the same SHA-256")
        else:
            require(re.fullmatch(r"sha256:[a-f0-9]{64}", asset.get("digest") or ""),
                    f"{name}: existing digest is unavailable; cannot safely replace")
            require(not immutable and replace_existing,
                    f"{name}: existing digest differs; replacement was not authorized")
            plan.append((name, True))
    return plan


def artifact_records(repository, run, tag, commit):
    pages = json.loads(gh("api", "--paginate", "--slurp",
                          f"repos/{repository}/actions/runs/{run['id']}/artifacts?per_page=100"))
    records = [record for page in pages for record in page["artifacts"]]
    names = release_names(tag)
    groups = {
        "windows-setup": {names[0], names[2]},
        "linux-appimage": {names[1], names[3]},
        "release-checksums": {names[4]},
    }
    selected = []
    for group, expected in groups.items():
        matches = [record for record in records if record["name"] == group and not record["expired"]]
        require(len(matches) == 1, f"Missing or ambiguous artifact: {group}")
        record = matches[0]
        origin = record["workflow_run"]
        require(origin["id"] == run["id"] and origin["repository_id"] == run["repository"]["id"]
                and origin["head_repository_id"] == run["head_repository"]["id"]
                and origin["head_sha"] == commit and origin["head_branch"] == tag,
                f"Artifact origin mismatch: {group}")
        require(re.fullmatch(r"sha256:[a-f0-9]{64}", record.get("digest") or ""),
                f"Artifact archive digest unavailable: {group}")
        selected.append((record, expected))
    return selected


def download_artifacts(repository, selected, directory):
    directory.mkdir()
    with tempfile.TemporaryDirectory() as tmp:
        for record, expected in selected:
            path = Path(tmp) / "artifact.zip"
            with path.open("wb") as stream:
                subprocess.run(["gh", "api", f"repos/{repository}/actions/artifacts/{record['id']}/zip"],
                               stdout=stream, check=True)
            require(f"sha256:{digest(path)}" == record["digest"],
                    f"Artifact archive digest mismatch: {record['name']}")
            with zipfile.ZipFile(path) as archive:
                members = archive.namelist()
                require(len(members) == len(expected) and set(members) == expected,
                        f"Unexpected archive members: {record['name']}")
                for name in members:
                    with archive.open(name) as source, (directory / name).open("xb") as destination:
                        shutil.copyfileobj(source, destination)


def recover(repository, tag, run_id, directory, replace_existing):
    require(re.fullmatch(r"[1-9][0-9]*", run_id), "Invalid workflow run ID")
    names = release_names(tag)
    commit = tag_commit(repository, tag)
    workflow = api(repository, "actions/workflows/release.yml")
    run = api(repository, f"actions/runs/{run_id}")
    validate_run(run, workflow, repository, tag, commit, run_id)
    print(f"Verified source run {run_id} for {tag} at {commit}")
    release = api(repository, f"releases/tags/{quote(tag, safe='')}")
    require(release["tag_name"] == tag, "Release tag mismatch")

    # Signed attestations independently enforce the actual refs/tags/... ref.
    selected = artifact_records(repository, run, tag, commit)
    download_artifacts(repository, selected, directory)
    verify_files(repository, tag, commit, directory, run_id, run["run_attempt"])

    # Decide whether every replacement is authorized before changing any remote asset.
    release = api(repository, f"releases/tags/{quote(tag, safe='')}")
    require(release["tag_name"] == tag, "Release tag mismatch")
    pages = json.loads(gh("api", "--paginate", "--slurp",
                          f"repos/{repository}/releases/{release['id']}/assets?per_page=100"))
    existing = [asset for page in pages for asset in page]
    plan = plan_upload(names, existing, directory, replace_existing, release.get("immutable", False))
    for name, replace in plan:
        require(tag_commit(repository, tag) == commit, "Tag moved during asset upload")
        command = ["gh", "release", "upload", tag, str(directory / name), "--repo", repository]
        if replace:
            command.append("--clobber")
        subprocess.run(command, check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    verify = sub.add_parser("verify")
    recover_parser = sub.add_parser("recover")
    for command in (verify, recover_parser):
        command.add_argument("--repo", required=True)
        command.add_argument("--tag", required=True)
        command.add_argument("--directory", type=Path, required=True)
    verify.add_argument("--commit", required=True)
    verify.add_argument("--run-id", required=True)
    verify.add_argument("--run-attempt", type=int, required=True)
    recover_parser.add_argument("--run-id", required=True)
    recover_parser.add_argument("--replace-existing", action="store_true")
    args = parser.parse_args()
    if args.command == "verify":
        verify_files(args.repo, args.tag, args.commit, args.directory, args.run_id, args.run_attempt)
    else:
        recover(args.repo, args.tag, args.run_id, args.directory, args.replace_existing)


if __name__ == "__main__":
    main()
