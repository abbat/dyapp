"""Reject untrusted APK producers without waiting for unrelated Apple jobs."""

import copy
import hashlib
import importlib.util
from pathlib import Path
import tempfile
from types import ModuleType
from typing import cast
from unittest import TestCase, main
import zipfile

import yaml

ROOT = Path(__file__).resolve().parents[1]


def load(name: str) -> ModuleType:
    spec = importlib.util.spec_from_file_location(
        name, ROOT / "tests/scripts" / (name + ".py")
    )
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


PRODUCER = load("android_visual_producer")
APKS = load("android_visual_apks")

SOURCE = "a" * 40
REPO = {"id": 7, "full_name": "abbat/dyapp"}
RUN = {
    "id": 42,
    "path": ".github/workflows/ci.yml",
    "event": "push",
    "head_branch": "main",
    "head_sha": SOURCE,
    "repository": REPO,
    "head_repository": REPO,
    "status": "in_progress",
}
JOB = {
    "name": "docker - android",
    "status": "completed",
    "conclusion": "success",
    "head_sha": SOURCE,
    "run_id": 42,
}
ARTIFACT = {
    "id": 13,
    "name": "android-runtime-packages",
    "expired": False,
    "digest": "sha256:" + "b" * 64,
    "workflow_run": {
        "id": 42,
        "head_sha": SOURCE,
        "head_branch": "main",
        "head_repository_id": 7,
    },
}


class AndroidVisualProducer(TestCase):
    def test_accepts_completed_android_while_other_jobs_run(self) -> None:
        result = PRODUCER.validate(RUN, [JOB], [ARTIFACT], "abbat/dyapp", 42)
        self.assertEqual(result["source_sha"], SOURCE)
        self.assertEqual(result["artifact_id"], "13")

    def test_rejects_untrusted_or_mismatched_run(self) -> None:
        changes = (
            {"id": 43},
            {"event": "pull_request"},
            {"head_branch": "dependabot/gradle"},
            {"head_repository": {"id": 9, "full_name": "fork/dyapp"}},
            {"path": ".github/workflows/other.yml"},
            {"head_sha": "invalid"},
        )
        for change in changes:
            with self.subTest(change=change), self.assertRaises(ValueError):
                PRODUCER.validate(
                    RUN | change, [JOB], [ARTIFACT], "abbat/dyapp", 42
                )

    def test_requires_one_successful_matching_build(self) -> None:
        for jobs in (
            [],
            [JOB, JOB],
            [JOB | {"conclusion": "failure"}],
            [JOB | {"status": "in_progress"}],
            [JOB | {"head_sha": "c" * 40}],
            [JOB | {"run_id": 43}],
        ):
            with self.subTest(jobs=jobs), self.assertRaises(ValueError):
                PRODUCER.validate(RUN, jobs, [ARTIFACT], "abbat/dyapp", 42)

    def test_rejects_expired_duplicate_or_wrong_source_artifact(self) -> None:
        for artifacts in (
            [],
            [ARTIFACT, ARTIFACT],
            [ARTIFACT | {"expired": True}],
            [ARTIFACT | {"digest": "unverified"}],
            [ARTIFACT | {"id": -1}],
        ):
            with (
                self.subTest(artifacts=artifacts),
                self.assertRaises(ValueError),
            ):
                PRODUCER.validate(RUN, [JOB], artifacts, "abbat/dyapp", 42)
        for key, value in (
            ("id", 43),
            ("head_sha", "c" * 40),
            ("head_branch", "feature"),
            ("head_repository_id", 9),
        ):
            artifact = copy.deepcopy(ARTIFACT)
            origin = cast(dict[str, object], ARTIFACT["workflow_run"])
            artifact["workflow_run"] = origin | {key: value}
            with self.subTest(key=key), self.assertRaises(ValueError):
                PRODUCER.validate(RUN, [JOB], [artifact], "abbat/dyapp", 42)


class AndroidVisualApks(TestCase):
    def setUp(self) -> None:
        temporary = tempfile.TemporaryDirectory(dir=ROOT / "build")
        self.addCleanup(temporary.cleanup)
        self.directory = Path(temporary.name)
        self.archive = self.directory / "producer.zip"
        self.packages = self.directory / "apks"

    def producer(self) -> dict[str, str]:
        origin = PRODUCER.validate(RUN, [JOB], [ARTIFACT], "abbat/dyapp", 42)
        origin["artifact_digest"] = (
            "sha256:" + hashlib.sha256(self.archive.read_bytes()).hexdigest()
        )
        return cast(dict[str, str], origin)

    def test_only_exact_apks_are_staged_with_bound_receipt(self) -> None:
        with zipfile.ZipFile(self.archive, "w") as archive:
            for name in APKS.APKS:
                archive.writestr(name, name)
            archive.writestr("debug/dyappd", "host binary")
        producer = self.producer()
        receipt = APKS.stage(self.archive, self.packages, producer)
        self.assertEqual(
            receipt,
            {
                **producer,
                "apk_sha256": {
                    name: hashlib.sha256(name.encode()).hexdigest()
                    for name in APKS.APKS
                },
            },
        )
        self.assertEqual(
            {
                path.relative_to(self.packages).as_posix()
                for path in self.packages.rglob("*")
                if path.is_file()
            },
            set(APKS.APKS),
        )

    def test_rejects_substituted_bytes_before_opening_archive(self) -> None:
        self.archive.write_bytes(b"first")
        producer = self.producer()
        self.archive.write_bytes(b"not even a zip file")
        with self.assertRaisesRegex(ValueError, "artifact digest mismatch"):
            APKS.stage(self.archive, self.packages, producer)
        self.assertFalse(self.packages.exists())

    def test_rejects_invalid_source_and_artifact_binding(self) -> None:
        self.archive.write_bytes(b"archive")
        producer = self.producer()
        for key in producer:
            with (
                self.subTest(key=key),
                self.assertRaisesRegex(ValueError, key),
            ):
                APKS.stage(self.archive, self.packages, producer | {key: ""})
        self.assertFalse(self.packages.exists())

    def test_rejects_missing_or_duplicate_apks(self) -> None:
        with zipfile.ZipFile(self.archive, "w") as archive:
            archive.writestr(APKS.APKS[0], b"base")
        with self.assertRaisesRegex(ValueError, "missing an APK"):
            APKS.stage(self.archive, self.packages, self.producer())
        with zipfile.ZipFile(self.archive, "a") as archive:
            archive.writestr(APKS.APKS[1], b"test")
            with self.assertWarns(UserWarning):
                archive.writestr(APKS.APKS[0], b"replacement")
        with self.assertRaisesRegex(ValueError, "Duplicate"):
            APKS.stage(self.archive, self.packages, self.producer())
        self.assertFalse(self.packages.exists())


class AndroidVisualWorkflow(TestCase):
    def test_capture_uses_trusted_tools_and_import_only_cache(self) -> None:
        workflow = (ROOT / ".github/workflows/android-visual.yml").read_text()
        producer, capture_and_bundle = workflow.split(
            "\n  capture:", maxsplit=1
        )
        capture, bundle = capture_and_bundle.split(
            "\n  readme-bundle:", maxsplit=1
        )
        self.assertIn('test "$CAPTURE_SOURCE" = "$GITHUB_SHA"', bundle)
        self.assertIn("uses: actions/attest-build-provenance@", bundle)
        self.assertIn(
            "github.event_name == 'workflow_dispatch' "
            "&& github.ref == 'refs/heads/main'",
            producer,
        )
        self.assertIn("ref: ${{ github.sha }}", producer)
        self.assertIn("ref: ${{ github.sha }}", capture)
        self.assertEqual(capture.count("uses: actions/checkout@"), 1)
        self.assertNotIn("android-visual-source", workflow)
        self.assertIn("DYAPP_BUILD_CACHE: gha", capture)
        self.assertIn(
            "env -u GITHUB_REF python3 tools/scripts/docker-local.py", capture
        )
        self.assertNotIn("--cache-to", capture)
        compose_path = ROOT / "tests/docker/compose.android-visual.yml"
        compose = compose_path.read_text()
        self.assertNotIn(":/app:ro", compose)
        self.assertNotIn(":/runner:ro", compose)
        self.assertEqual(compose.count(":/app/build:ro"), 1)
        self.assertEqual(compose.count(":/runner/tests/scripts:ro"), 2)
        self.assertEqual(compose.count(":/runner/tools/scripts:ro"), 2)
        document = yaml.safe_load(compose)
        checker_tools = "../../tools/scripts:/runner/tools/scripts:ro"
        for service in ("emulator", "capture"):
            options = document["services"][service]
            self.assertIn(checker_tools, options["volumes"])
            check_logs = options["environment"]["DYAPP_CHECK_LOG_DIR"]
            self.assertEqual(check_logs, "/visual-runtime/check-output")
            self.assertIn(
                "../../build/android-visual-runtime:/visual-runtime",
                options["volumes"],
            )

    def test_system_lock_mounts_verified_apks_only_for_its_guest(self) -> None:
        workflow = (ROOT / ".github/workflows/android-visual.yml").read_text()
        steps = yaml.safe_load(workflow)["jobs"]["capture"]["steps"]
        overlay = "tests/docker/compose.android-system-app-lock.yml"
        system_lock = next(
            step
            for step in steps
            if step.get("name") == "check native system app lock"
        )
        self.assertIn(f"-f {overlay}", system_lock["run"])
        self.assertEqual(workflow.count(overlay), 1)
        self.assertEqual(
            system_lock["if"], "inputs.suite == 'system-app-lock'"
        )

        base = ROOT / "tests/docker/compose.android-visual.yml"
        services = yaml.safe_load(base.read_text())["services"]
        verified_apks = "${DYAPP_VISUAL_PACKAGES:?}:/app/build:ro"
        self.assertIn(verified_apks, services["capture"]["volumes"])
        self.assertNotIn(verified_apks, services["emulator"]["volumes"])
        self.assertEqual(
            yaml.safe_load((ROOT / overlay).read_text()),
            {"services": {"emulator": {"volumes": [verified_apks]}}},
        )

    def test_verifies_exact_artifact_and_does_not_forward_token(self) -> None:
        workflow = (ROOT / ".github/workflows/android-visual.yml").read_text()
        _, capture = workflow.split("\n  capture:", maxsplit=1)
        self.assertIn(
            "ARTIFACT_ID: ${{ needs.producer.outputs.artifact_id }}", capture
        )
        self.assertIn(
            "ARTIFACT_DIGEST: ${{ needs.producer.outputs.artifact_digest }}",
            capture,
        )
        self.assertIn("/actions/artifacts/$ARTIFACT_ID/zip", capture)
        authenticated, transfer = capture.split(
            "env -u GH_TOKEN curl", maxsplit=1
        )
        self.assertNotIn("--location", authenticated)
        self.assertNotIn("Authorization:", transfer)
        self.assertLess(
            capture.index("tests/scripts/android_visual_apks.py"),
            capture.index("docker compose"),
        )


if __name__ == "__main__":
    main()
