"""Release admission covers every gate and every published artifact."""

import hashlib
import importlib.util
import json
import subprocess
import tempfile
import unittest
from collections.abc import Sequence
from pathlib import Path

import yaml

SCRIPT = Path(__file__).parents[1] / "tools/scripts/release-checklist.py"
SPEC = importlib.util.spec_from_file_location("release_checklist", SCRIPT)
assert SPEC is not None and SPEC.loader is not None, (
    "Python source loader is unavailable"
)
CHECKLIST = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECKLIST)
TAG = "v0.0.1"
COMMIT = "a" * 40
IMAGE = "ghcr.io/abbat/dyappd@sha256:" + "b" * 64
ATTESTED = b'[{"verificationResult":{"statement":{}}}]'


def release_files(root: Path) -> None:
    for name in (
        "Cargo.toml",
        "clients/linux/Cargo.toml",
        "clients/macos/Cargo.toml",
        "clients/windows/Cargo.toml",
    ):
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        section = "workspace.package" if name == "Cargo.toml" else "package"
        path.write_text(f'[{section}]\nversion = "0.0.1"\n')
    android = root / "clients/android/app/build.gradle"
    android.parent.mkdir(parents=True)
    android.write_text('versionName "0.0.1"\n')
    ios = root / "clients/ios/project.yml"
    ios.parent.mkdir(parents=True)
    ios.write_text('MARKETING_VERSION: "0.0.1"\n')
    (root / "CHANGELOG.md").write_text("# Changelog\n\n## 0.0.1\n")


class ReleaseChecklist(unittest.TestCase):
    def test_apple_feed_requires_verified_release_archives(self) -> None:
        verify = CHECKLIST.load_module("verify-release-packages.py")
        build = CHECKLIST.load_module("build-update-feed.py")
        payload = b"Apple release archive"
        digest = hashlib.sha256(payload).hexdigest()
        for target, suffix in (
            ("macos-universal", "universal-macos-unsigned.zip"),
            ("ios", "arm64-ios-unsigned.ipa"),
        ):
            name = f"dyapp-{TAG[1:]}-{suffix}"
            release = {
                "tag_name": TAG,
                "draft": False,
                "prerelease": False,
                "published_at": "2026-10-23T00:00:00Z",
                "assets": [
                    {
                        "name": name,
                        "digest": "sha256:" + digest,
                        "size": len(payload),
                        "state": "uploaded",
                    }
                ],
            }
            for changed, attested, error in (
                (False, True, None),
                (True, True, "digest mismatch"),
                (False, False, "attestation"),
            ):

                def run(
                    args: Sequence[str],
                    timeout: int = 120,
                    *,
                    release_metadata: str = json.dumps(release),
                    archive_name: str = name,
                    archive: bytes = payload.upper() if changed else payload,
                    provenance: bytes = ATTESTED if attested else b"[]",
                ) -> bytes:
                    if args[0] == "git":
                        return COMMIT.encode()
                    if args[:2] == ["gh", "api"]:
                        return release_metadata.encode()
                    if args[:3] == ["gh", "release", "download"]:
                        self.assertEqual(
                            args[args.index("-p") + 1], archive_name
                        )
                        directory = Path(args[args.index("-D") + 1])
                        (directory / archive_name).write_bytes(archive)
                        return b""
                    if args[:3] == ["gh", "attestation", "verify"]:
                        self.assertIn(COMMIT, args)
                        self.assertIn(f"refs/tags/{TAG}", args)
                        return provenance
                    raise AssertionError(args)

                with self.subTest(target=target, error=error):
                    if error is not None:
                        with self.assertRaisesRegex(ValueError, error):
                            verify.inventory(TAG, run)
                    else:
                        inventory = verify.inventory(TAG, run)
                        feed = build.build(inventory)
                        self.assertEqual(
                            feed["targets"][target],
                            {
                                "version": TAG[1:],
                                "tag": TAG,
                                "method": "build-from-source",
                            },
                        )

                        inventory["releases"][0]["targets"][target] = {
                            "method": "package",
                            "asset": name,
                        }
                        with self.assertRaisesRegex(
                            ValueError, "unexpected package asset"
                        ):
                            build.build(inventory)

    def test_android_release_signer_formats_use_the_same_pin(self) -> None:
        sdk = CHECKLIST.load_module("android-release-package.py")
        pin = "a" * 64
        legacy = f"Signer #1 certificate SHA-256 digest: {pin}\n"
        v3 = f"V3.0 Signer: certificate SHA-256 digest: {pin}\n"
        self.assertEqual(sdk.signer_certificate(legacy.encode(), pin), pin)
        self.assertEqual(sdk.signer_certificate(v3.encode(), pin), pin)
        for output in (v3 + legacy, v3 + v3, v3.replace(pin, "b" * 64)):
            with self.subTest(output=output), self.assertRaises(ValueError):
                sdk.signer_certificate(output.encode(), pin)

    def test_manifests_and_changelog_must_match_the_tag(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            release_files(root)
            android = root / "clients/android/app/build.gradle"
            self.assertEqual(len(CHECKLIST.check_versions(root, TAG)), 6)
            android.write_text('versionName "0.0.2"\n')
            with self.assertRaisesRegex(ValueError, "manifest versions"):
                CHECKLIST.check_versions(root, TAG)
            android.write_text('versionName "0.0.1"\n')
            (root / "CHANGELOG.md").write_text("# Changelog\n")
            with self.assertRaisesRegex(ValueError, "changelog"):
                CHECKLIST.check_versions(root, TAG)
            (root / "CHANGELOG.md").write_text("## 0.0.1\n## 0.0.1\n")
            with self.assertRaisesRegex(ValueError, "one entry"):
                CHECKLIST.check_versions(root, TAG)

    def test_latest_required_check_must_be_green(self) -> None:
        runs = [
            {
                "id": number,
                "name": name,
                "status": "completed",
                "conclusion": "success",
            }
            for number, name in enumerate(sorted(CHECKLIST.REQUIRED_CHECKS))
        ]
        runs.extend(
            [
                {
                    "id": 100,
                    "name": "audit",
                    "status": "completed",
                    "conclusion": "failure",
                },
                {
                    "id": 101,
                    "name": "audit",
                    "status": "completed",
                    "conclusion": "success",
                },
            ]
        )
        checks = CHECKLIST.latest_checks(
            {"total_count": len(runs), "check_runs": runs}
        )
        CHECKLIST.require_checks(checks)
        runs.append(
            {
                "id": 102,
                "name": "audit",
                "status": "in_progress",
                "conclusion": None,
            }
        )
        checks = CHECKLIST.latest_checks(
            {"total_count": len(runs), "check_runs": runs}
        )
        with self.assertRaisesRegex(ValueError, "audit.*in_progress"):
            CHECKLIST.require_checks(checks)
        with self.assertRaisesRegex(ValueError, "incomplete"):
            CHECKLIST.latest_checks(
                {"total_count": 101, "check_runs": runs[:100]}
            )

    def test_dry_run_is_pinned_to_the_release_commit(self) -> None:
        run = {
            "id": 42,
            "head_sha": COMMIT,
            "event": "workflow_dispatch",
            "status": "completed",
            "conclusion": "success",
        }
        self.assertEqual(
            CHECKLIST.rehearsal({"workflow_runs": [run]}, COMMIT), 42
        )
        run["head_sha"] = "b" * 40
        with self.assertRaisesRegex(ValueError, "dry-run"):
            CHECKLIST.rehearsal({"workflow_runs": [run]}, COMMIT)

    def test_hatches_and_accepted_risks_are_listed(self) -> None:
        history = """a{sha}
Large-Change: generated bindings
+++ b/tests/scripts/baselines.toml
+"test" = "2026-11-01"
+++ b/rust/example.rs
+#[mutants::skip]
""".format(sha="a" * 40)
        self.assertEqual(
            CHECKLIST.escape_hatches(history),
            [
                "Large-Change: generated bindings",
                'flaky quarantine: "test" = "2026-11-01"',
                "mutants::skip",
            ],
        )
        controls = """id,scope,level,title,status,evidence
C-1,apps,L2,Encryption,accepted,ADR 0005
C-2,apps,L2,Input,open,issue 1
"""
        matrix = """component,category,status,evidence
messaging,disclosure-of-information,accepted,Metadata is visible
"""
        self.assertEqual(
            CHECKLIST.accepted_risks(matrix, controls),
            [
                "C1 messaging disclosure-of-information: Metadata is visible",
                "C2 C-1: ADR 0005",
            ],
        )
        with self.assertRaisesRegex(ValueError, "no valid status"):
            CHECKLIST.accepted_risks("", "id,status,evidence\nC-3,,\n")

    def test_publish_passes_the_pushed_image_reference(self) -> None:
        workflow = SCRIPT.parents[2] / ".github/workflows/release.yml"
        publish = yaml.safe_load(workflow.read_text())["jobs"]["publish"]
        name = "verify every attestation before publication"
        verify = next(
            step for step in publish["steps"] if step.get("name") == name
        )
        image, digest = IMAGE.split("@")
        env = {
            key: value.replace("${{ steps.image.outputs.digest }}", digest)
            for key, value in verify["env"].items()
        }
        result = subprocess.run(
            [
                "bash",
                "-ec",
                'python3() { printf "%s\\n" "$@"; }\n' + verify["run"],
            ],
            env={**env, "IMAGE": image, "GITHUB_REF_NAME": TAG},
            capture_output=True,
            text=True,
            timeout=10,
            check=True,
        )
        self.assertEqual(
            result.stdout.splitlines(),
            [
                "-B",
                "tools/scripts/release-checklist.py",
                "attest",
                TAG,
                "build/release",
                IMAGE,
            ],
        )

    def test_every_release_file_and_the_image_are_attested(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            directory = Path(temporary)
            for name in CHECKLIST.release_names(TAG[1:]):
                (directory / name).write_bytes(b"artifact")
            calls: list[list[str]] = []

            def run(args: Sequence[str]) -> bytes:
                calls.append(list(args))
                if args[0] == "git":
                    return COMMIT.encode()
                self.assertEqual(args[:3], ["gh", "attestation", "verify"])
                return ATTESTED

            names = CHECKLIST.attest(TAG, directory, IMAGE, run)
            windows_sbom = f"dyapp-{TAG[1:]}-windows.spdx.json"
            self.assertIn(windows_sbom, names)
            self.assertIn(
                str(directory / windows_sbom), [call[3] for call in calls[2:]]
            )
            macos_sbom = f"dyapp-{TAG[1:]}-macos.spdx.json"
            self.assertIn(macos_sbom, names)
            self.assertIn(
                str(directory / macos_sbom), [call[3] for call in calls[2:]]
            )
            ios_sbom = f"dyapp-{TAG[1:]}-ios.spdx.json"
            self.assertIn(ios_sbom, names)
            self.assertIn(
                str(directory / ios_sbom), [call[3] for call in calls[2:]]
            )
            self.assertIn(f"dyapp-{TAG[1:]}-android.spdx.json", names)
            readme = {
                "dyapp-readme-chat-en.webp",
                "dyapp-readme-chat-ru.webp",
                "dyapp-readme-search-en.webp",
                "dyapp-readme-search-ru.webp",
                "dyapp-readme-manifest.json",
            }
            self.assertEqual(
                {name for name in names if name.startswith("dyapp-readme-")},
                readme,
            )
            verified = {Path(call[3]).name for call in calls[2:-1]}
            self.assertLessEqual(readme, verified)
            self.assertEqual(len(names), 20)
            self.assertEqual(len(calls), 23)
            for call in calls[2:]:
                for option, expected in (
                    ("--source-ref", "refs/tags/" + TAG),
                    ("--source-digest", COMMIT),
                    ("--signer-workflow", CHECKLIST.SIGNER),
                ):
                    self.assertEqual(call[call.index(option) + 1], expected)
                self.assertIn("--deny-self-hosted-runners", call)
            self.assertEqual(calls[-1][3], "oci://" + IMAGE)

    def test_missing_extra_or_unattested_artifacts_fail(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            directory = Path(temporary)
            for name in CHECKLIST.release_names(TAG[1:]):
                (directory / name).write_bytes(b"artifact")
            (directory / "SHA256SUMS").unlink()
            with self.assertRaisesRegex(ValueError, "inventory mismatch"):
                CHECKLIST.attest(TAG, directory, IMAGE, lambda _: ATTESTED)
            (directory / "SHA256SUMS").write_bytes(b"checksums")
            image = directory / "dyapp-readme-chat-ru.webp"
            image.unlink()
            with self.assertRaisesRegex(
                ValueError, "missing=.*dyapp-readme-chat-ru.webp"
            ):
                CHECKLIST.attest(TAG, directory, IMAGE, lambda _: ATTESTED)
            image.write_bytes(b"artifact")
            (directory / "unexpected").write_bytes(b"extra")
            with self.assertRaisesRegex(ValueError, "inventory mismatch"):
                CHECKLIST.attest(TAG, directory, IMAGE, lambda _: ATTESTED)
            (directory / "unexpected").unlink()
            calls: list[list[str]] = []

            def empty(args: Sequence[str]) -> bytes:
                calls.append(list(args))
                if args[0] == "git":
                    return COMMIT.encode()
                return b"[]"

            with self.assertRaisesRegex(ValueError, "no verified attestation"):
                CHECKLIST.attest(TAG, directory, IMAGE, empty)
            self.assertEqual(len(calls), 3)

    def test_rehearsal_requires_current_nonempty_artifacts(self) -> None:
        name = "dyappd-release-qa"
        artifact: dict[str, object] = {
            "name": name,
            "id": 21,
            "expired": False,
            "size_in_bytes": 100,
        }
        invalid: tuple[list[dict[str, object]], ...] = (
            [],
            [artifact, artifact],
            [dict(artifact, expired=True)],
            [dict(artifact, size_in_bytes=0)],
            [dict(artifact, name="apple-macos-unsigned")],
        )
        for artifacts in invalid:
            with self.subTest(artifacts=artifacts):

                def run(args: Sequence[str]) -> bytes:
                    endpoint, artifact_name = args[-1].split("?name=")
                    self.assertTrue(endpoint.endswith("/42/artifacts"))
                    rows = artifacts
                    if artifact_name != name:
                        rows = [dict(artifact, name=artifact_name)]
                    return json.dumps(
                        {"total_count": len(rows), "artifacts": rows}
                    ).encode()

                with self.assertRaisesRegex(ValueError, name):
                    CHECKLIST.rehearsal_artifacts(42, run)

    def test_preflight_builds_the_complete_approval_report(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            release_files(root)
            security = root / "docs/security"
            security.mkdir(parents=True)
            (security / "threat-matrix.csv").write_text(
                "component,category,status,evidence\n"
                "release,repudiation,accepted,No legal non-repudiation\n"
            )
            (security / "controls.csv").write_text(
                "id,scope,level,title,status,evidence\n"
                "C-1,apps,L2,Input,mitigated,test_input\n"
            )
            checks = [
                {
                    "id": number,
                    "name": name,
                    "status": "completed",
                    "conclusion": "success",
                }
                for number, name in enumerate(
                    sorted(CHECKLIST.REQUIRED_CHECKS)
                )
            ]

            def run(args: Sequence[str]) -> bytes:
                if args[0] == "git":
                    return {
                        "rev-parse": COMMIT.encode(),
                        "status": b"",
                        "tag": TAG.encode(),
                        "log": b"Large-Change: release fixture\n",
                    }[args[1]]
                if args[:2] == ["gh", "api"]:
                    if "/runs/42/artifacts?name=" in args[2]:
                        name = args[2].rsplit("=", 1)[1]
                        ids = {
                            "android-release-rehearsal-startup": 31,
                            "android-release-unsigned": 28,
                            "apple-ios-unsigned": 21,
                            "apple-macos-unsigned": 22,
                            "apple-rehearsal-checksums": 27,
                            "dyappd-release-qa": 29,
                            "release-readme": 30,
                            "release-rehearsal-sboms": 23,
                            "linux-client-release": 24,
                            "windows-rehearsal-checksums": 25,
                            "windows-release-zip": 26,
                        }
                        return json.dumps(
                            {
                                "total_count": 1,
                                "artifacts": [
                                    {
                                        "name": name,
                                        "id": ids[name],
                                        "expired": False,
                                        "size_in_bytes": 100,
                                    }
                                ],
                            }
                        ).encode()
                    payload = (
                        {
                            "workflow_runs": [
                                {
                                    "id": 42,
                                    "head_sha": COMMIT,
                                    "event": "workflow_dispatch",
                                    "status": "completed",
                                    "conclusion": "success",
                                }
                            ]
                        }
                        if "workflows/release.yml" in args[2]
                        else {"total_count": len(checks), "check_runs": checks}
                    )
                    return json.dumps(payload).encode()
                raise AssertionError(args)

            def local_only(args: Sequence[str]) -> bytes:
                self.assertEqual(args[0], "git", args)
                return run(args)

            tagged = CHECKLIST.preflight(TAG, root, local_only)
            self.assertEqual(tagged["commit"], COMMIT)
            self.assertNotIn("checks", tagged)
            self.assertNotIn("rehearsal_run", tagged)
            self.assertIn(COMMIT, CHECKLIST.markdown(tagged))

            report = CHECKLIST.preflight(TAG, root, run, candidate=True)
            self.assertEqual(report["commit"], COMMIT)
            self.assertIsNone(report["previous"])
            self.assertEqual(report["rehearsal_run"], 42)
            self.assertEqual(
                report["rehearsal_artifacts"],
                {
                    "android-release-rehearsal-startup": 31,
                    "android-release-unsigned": 28,
                    "apple-ios-unsigned": 21,
                    "apple-macos-unsigned": 22,
                    "apple-rehearsal-checksums": 27,
                    "dyappd-release-qa": 29,
                    "release-readme": 30,
                    "release-rehearsal-sboms": 23,
                    "linux-client-release": 24,
                    "windows-rehearsal-checksums": 25,
                    "windows-release-zip": 26,
                },
            )
            self.assertEqual(
                report["escape_hatches"], ["Large-Change: release fixture"]
            )
            self.assertEqual(
                report["accepted_risks"],
                ["C1 release repudiation: No legal non-repudiation"],
            )

            def untagged(args: Sequence[str]) -> bytes:
                if args[:2] == ["git", "rev-parse"] and args[-1] != "HEAD":
                    raise ValueError("tag has not been created")
                if args[:2] in (["git", "tag"], ["git", "log"]):
                    self.assertIn(COMMIT, args)
                    self.assertNotIn(TAG, args)
                return run(args)

            self.assertEqual(
                CHECKLIST.preflight(TAG, root, untagged, candidate=True),
                report,
            )
            with self.assertRaisesRegex(
                ValueError, "tag has not been created"
            ):
                CHECKLIST.preflight(TAG, root, untagged)

    def test_candidate_rejects_uncommitted_manifest_before_remote_checks(
        self,
    ) -> None:
        def run(args: Sequence[str]) -> bytes:
            if args[:2] == ["git", "rev-parse"]:
                return COMMIT.encode()
            if args[:2] == ["git", "status"]:
                return b" M Cargo.toml\n"
            raise AssertionError(args)

        with self.assertRaisesRegex(ValueError, "uncommitted tracked changes"):
            CHECKLIST.preflight(TAG, run=run, candidate=True)

    def test_report_names_the_approval_items(self) -> None:
        report = {
            "tag": TAG,
            "commit": COMMIT,
            "previous": None,
            "rehearsal_run": 42,
            "rehearsal_artifacts": {
                "apple-ios-unsigned": 21,
                "release-rehearsal-sboms": 23,
            },
            "checks": {"required": "success"},
            "escape_hatches": ["Large-Change: fixture"],
            "accepted_risks": ["C1 example"],
        }
        rendered = CHECKLIST.markdown(report)
        self.assertIn("Large-Change: fixture", rendered)
        self.assertIn("C1 example", rendered)
        self.assertIn("/actions/runs/42/artifacts/21", rendered)
        self.assertIn("/actions/runs/42/artifacts/23", rendered)
        self.assertIn(str(COMMIT), rendered)


if __name__ == "__main__":
    unittest.main()
