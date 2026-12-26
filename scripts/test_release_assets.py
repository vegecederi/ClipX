"""Regression tests for tag-bound release recovery. No remote mutations."""
import copy
import json
import subprocess
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch

import release_assets as assets

REPO = "vegecederi/ClipX"
TAG = "v26.4.1"
COMMIT = "a" * 40
WORKFLOW = {"id": 42, "path": assets.WORKFLOW}
RUN = {
    "id": 123, "workflow_id": 42, "path": assets.WORKFLOW,
    "repository": {"full_name": REPO, "id": 12}, "head_repository": {"full_name": REPO, "id": 12},
    "event": "push", "status": "completed", "conclusion": "success",
    "head_sha": COMMIT, "head_branch": TAG,
}


class ReleasePolicyTests(unittest.TestCase):
    def test_valid_run(self):
        assets.validate_run(RUN, WORKFLOW, REPO, TAG, COMMIT, "123")

    def test_invalid_runs_rejected(self):
        for key, value in [
            ("id", 456), ("workflow_id", 78), ("path", ".github/workflows/ci.yml"),
            ("repository", {"full_name": "other/ClipX"}),
            ("head_repository", {"full_name": "other/ClipX"}),
            ("event", "pull_request"), ("status", "in_progress"),
            ("conclusion", "failure"), ("head_sha", "b" * 40), ("head_branch", "main"),
        ]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                run = copy.deepcopy(RUN)
                run[key] = value
                assets.validate_run(run, WORKFLOW, REPO, TAG, COMMIT, "123")

    def test_annotated_tag_peeled(self):
        with patch.object(assets, "api", side_effect=[
            {"ref": f"refs/tags/{TAG}", "object": {"type": "tag", "sha": "c" * 40}},
            {"object": {"type": "commit", "sha": COMMIT}},
        ]):
            self.assertEqual(assets.tag_commit(REPO, TAG), COMMIT)

    def test_invalid_tag_rejected(self):
        for tag in ["main", "v../../main", "--help", "v26.4/other"]:
            with self.subTest(tag=tag), self.assertRaises(ValueError):
                assets.release_names(tag)

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.directory = Path(self.temp.name)
        self.names = assets.release_names(TAG)
        for name in self.names[:-1]:
            (self.directory / name).write_text(name)
        checksums = "".join(f"{assets.digest(self.directory / n)}  {n}\n" for n in self.names[:-1])
        (self.directory / self.names[-1]).write_text(checksums)

    def signed_invocation(self, run_id="123", attempt="1"):
        return json.dumps([{"verificationResult": {"signature": {"certificate": {
            "runInvocationURI": f"https://github.com/{REPO}/actions/runs/{run_id}/attempts/{attempt}"
        }}}}]).encode()

    def test_file_attestations_enforce_source_ref_digest_and_workflow(self):
        with patch.object(assets, "tag_commit", return_value=COMMIT), patch.object(assets, "gh", return_value=self.signed_invocation()) as verify:
            assets.verify_files(REPO, TAG, COMMIT, self.directory, "123", 1)
            self.assertEqual(verify.call_count, len(self.names))
            for call in verify.call_args_list:
                cmd = call.args
                self.assertEqual(cmd[cmd.index("--source-ref") + 1], f"refs/tags/{TAG}")
                self.assertEqual(cmd[cmd.index("--source-digest") + 1], COMMIT)
                self.assertEqual(cmd[cmd.index("--signer-workflow") + 1], f"{REPO}/{assets.WORKFLOW}")

    def test_corrupt_or_missing_artifact_rejected_before_attestation(self):
        (self.directory / self.names[0]).write_text("tampered")
        with patch.object(assets, "tag_commit", return_value=COMMIT), patch.object(assets, "gh", return_value=self.signed_invocation()) as verify:
            with self.assertRaises(ValueError):
                assets.verify_files(REPO, TAG, COMMIT, self.directory, "123", 1)
            verify.assert_not_called()

    def test_attestation_failure_stops_recovery(self):
        with patch.object(assets, "tag_commit", return_value=COMMIT), patch.object(
                assets, "gh", side_effect=subprocess.CalledProcessError(1, "gh")):
            with self.assertRaises(subprocess.CalledProcessError):
                assets.verify_files(REPO, TAG, COMMIT, self.directory, "123", 1)

    def test_attestation_from_wrong_run_or_future_attempt_is_rejected(self):
        for run_id, attempt in [("124", "1"), ("123", "2")]:
            with self.subTest(run_id=run_id, attempt=attempt), patch.object(
                    assets, "tag_commit", return_value=COMMIT), patch.object(
                    assets, "gh", return_value=self.signed_invocation(run_id, attempt)):
                with self.assertRaisesRegex(ValueError, "selected workflow run"):
                    assets.verify_files(REPO, TAG, COMMIT, self.directory, "123", 1)

    def test_existing_digest_requires_explicit_replacement(self):
        name = self.names[0]
        same = {"name": name, "digest": f"sha256:{assets.digest(self.directory / name)}"}
        different = {"name": name, "digest": "sha256:" + "b" * 64}
        self.assertEqual(assets.plan_upload([name], [same], self.directory, False, False), [])
        self.assertEqual(assets.plan_upload([name], [], self.directory, False, False), [(name, False)])
        with self.assertRaises(ValueError):
            assets.plan_upload([name], [different], self.directory, False, False)
        self.assertEqual(assets.plan_upload([name], [different], self.directory, True, False), [(name, True)])
        with self.assertRaises(ValueError):
            assets.plan_upload([name], [different], self.directory, True, True)
        with self.assertRaises(ValueError):
            assets.plan_upload([name], [{"name": name, "digest": None}], self.directory, True, False)

    def test_artifact_records_enforce_origin(self):
        origin = {"id": 123, "repository_id": 12, "head_repository_id": 12,
                  "head_sha": COMMIT, "head_branch": TAG}
        records = [{"name": name, "id": index, "expired": False,
                    "digest": "sha256:" + "a" * 64, "workflow_run": dict(origin)}
                   for index, name in enumerate(("windows-setup", "linux-appimage", "release-checksums"))]
        with patch.object(assets, "gh", return_value=json.dumps([{"artifacts": records}]).encode()):
            self.assertEqual(len(assets.artifact_records(REPO, RUN, TAG, COMMIT)), 3)
        records[0]["workflow_run"]["head_sha"] = "b" * 40
        with patch.object(assets, "gh", return_value=json.dumps([{"artifacts": records}]).encode()):
            with self.assertRaises(ValueError):
                assets.artifact_records(REPO, RUN, TAG, COMMIT)

    def test_download_rejects_bad_digest_and_unexpected_zip_members(self):
        path = self.directory / "fixture.zip"
        with zipfile.ZipFile(path, "w") as archive:
            archive.writestr("../escape", b"bad")
        content = path.read_bytes()
        record = {"name": "windows-setup", "id": 1, "digest": "sha256:" + "b" * 64}

        def mock_download(*args, stdout, **kwargs):
            stdout.write(content)

        with patch.object(assets.subprocess, "run", side_effect=mock_download):
            with self.assertRaisesRegex(ValueError, "digest mismatch"):
                assets.download_artifacts(REPO, [(record, {self.names[0]})], self.directory / "bad-digest")
            record["digest"] = "sha256:" + assets.digest(path)
            with self.assertRaisesRegex(ValueError, "Unexpected archive members"):
                assets.download_artifacts(REPO, [(record, {self.names[0]})], self.directory / "bad-members")

    def test_verified_zip_extracts_exact_expected_files(self):
        path = self.directory / "valid.zip"
        name = self.names[0]
        with zipfile.ZipFile(path, "w") as archive:
            archive.writestr(name, b"installer")
        content = path.read_bytes()
        record = {"name": "windows-setup", "id": 1, "digest": "sha256:" + assets.digest(path)}

        def mock_download(*args, stdout, **kwargs):
            stdout.write(content)

        with patch.object(assets.subprocess, "run", side_effect=mock_download):
            output = self.directory / "verified"
            assets.download_artifacts(REPO, [(record, {name})], output)
            self.assertEqual((output / name).read_bytes(), b"installer")

    def test_external_inventory_matches_download_pins(self):
        root = Path(__file__).resolve().parents[1]
        pins = json.loads((root / "packaging/external-components.json").read_text())
        source = "\n".join((root / name).read_text() for name in [
            ".github/workflows/release.yml", "packaging/linux/downloads.sha256",
            "packaging/linux/build-appimage.sh",
        ])
        for platform, tools in pins.items():
            for tool in tools:
                with self.subTest(platform=platform, component=tool["name"]):
                    self.assertRegex(tool["sha256"], r"^[a-f0-9]{64}$")
                    self.assertIn(tool["sha256"], source)
                    self.assertIn(tool["url"], source)


if __name__ == "__main__":
    unittest.main()
