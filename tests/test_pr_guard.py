"""Fixture diffs for the pull request review guard."""

import typing


import contextlib
import datetime as dt
import importlib.util
import io
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import sys
import tempfile
import unittest
import unittest.mock as mock

if typing.TYPE_CHECKING:
    import fixture_contracts as fc

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "tests/scripts/pr-guard.py"
spec = importlib.util.spec_from_file_location("pr_guard", SCRIPT)
assert spec is not None and spec.loader is not None, (
    "Python source loader is unavailable"
)
guard = importlib.util.module_from_spec(spec)
spec.loader.exec_module(guard)
SOURCE = "registry+https://github.com/rust-lang/crates.io-index"
NOW = dt.datetime(2026, 10, 23, tzinfo=dt.timezone.utc)


def lock(source: "str" = SOURCE) -> "str":
    return (
        'version = 4\n\n[[package]]\nname = "example"\n'
        'version = "1.0.0"\n'
        f'source = "{source}"\nchecksum = "{"a" * 64}"\n'
    )


class PullRequestGuardTests(unittest.TestCase):
    def setUp(self) -> None:
        Path("build/tmp").mkdir(parents=True, exist_ok=True)
        self.temp = tempfile.TemporaryDirectory(dir="build/tmp")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name).resolve()
        self.previous = Path.cwd()
        os.chdir(self.root)
        self.addCleanup(os.chdir, self.previous)
        self.git("init", "-q")
        self.write("README.md", "fixture\n")
        self.base = self.commit()

    def git(self, *args: str) -> str:
        result = subprocess.run(
            [
                "git",
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.com",
                "-c",
                "commit.gpgsign=false",
                *args,
            ],
            capture_output=True,
            text=True,
            check=True,
        )
        return result.stdout.strip()

    def write(self, path: str, content: str = "changed\n") -> None:
        file = self.root / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(content)

    def commit(self) -> "str":
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "fixture")
        return self.git("rev-parse", "HEAD")

    def check(
        self,
        files: "typing.Mapping[str, str]",
        published: "fc.PublicationLookup" = None,
    ) -> "tuple[bool, str]":
        for path, content in files.items():
            self.write(path, content)
        head = self.commit()
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            with mock.patch.object(guard, "published", side_effect=published):
                ok = guard.check(self.base, head, now=NOW)
        return ok, output.getvalue()

    def fast(
        self, base: str | None, *, beads: bool = False
    ) -> subprocess.CompletedProcess[str]:
        scripts = self.root / "tests/scripts"
        scripts.mkdir(parents=True, exist_ok=True)
        for name in (
            "binary_policy.py",
            "check-fast-precommit.py",
            "pr-guard.py",
        ):
            shutil.copyfile(SCRIPT.with_name(name), scripts / name)
        config = (ROOT / ".pre-commit-config.yaml").read_text()
        entry = next(
            line for line in config.splitlines() if "fast-precommit.py" in line
        )
        command = shlex.split(entry.split("entry: ", 1)[1])
        if beads:
            command = ["sh", str(ROOT / ".beads/hooks/pre-commit")]
        with tempfile.TemporaryDirectory(
            dir=self.previous / "build/tmp"
        ) as directory:
            isolated = Path(directory)
            tools = {
                "git": shutil.which("git"),
                "python3": sys.executable,
                "sh": shutil.which("sh"),
            }
            for name, executable in tools.items():
                assert executable is not None
                (isolated / name).symlink_to(executable)
            (isolated / "sitecustomize.py").write_text(
                "import socket\n"
                "def blocked(*args, **kwargs):\n"
                "    raise RuntimeError('unexpected network in fast hook')\n"
                "socket.create_connection = blocked\n"
            )
            environment = dict(
                os.environ, PATH=directory, PYTHONPATH=directory
            )
            environment.pop("DYAPP_PR_BASE", None)
            if base is not None:
                environment["DYAPP_PR_BASE"] = base
            return subprocess.run(
                command,
                env=environment,
                capture_output=True,
                text=True,
                check=False,
                timeout=15,
            )

    def test_both_fast_hooks_block_mixed_staged_paths(self) -> None:
        self.write("rust/example.rs")
        self.write("tests/scripts/a runner.sh")
        self.git("add", "-A")
        for beads in (False, True):
            with self.subTest(beads=beads):
                result = self.fast(self.base, beads=beads)
                self.assertEqual(result.returncode, 1, result.stderr)
                self.assertIn("FAIL PR path scope", result.stderr)
                self.assertIn(
                    "infra: 'tests/scripts/a runner.sh'", result.stderr
                )
                self.assertIn("code: 'rust/example.rs'", result.stderr)

    def test_dependency_scope_has_no_registry_lookup(self) -> None:
        self.write("Cargo.lock", lock())
        self.write("docs/fixture.md")
        self.git("add", "-A")
        self.assertEqual(self.fast(self.base).returncode, 0)
        runner = "tests/scripts/runner.sh"
        self.write(runner)
        self.git("add", "--", runner)
        self.assertIn("deps: 'Cargo.lock'", self.fast(self.base).stderr)
        self.git("reset", "--", runner)
        self.git("commit", "-qm", "dependencies")
        self.git("add", "--", runner)
        result = self.fast(self.base)
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("deps: 'Cargo.lock'", result.stderr)

    def test_explicit_stacked_base_and_unstaged_changes(self) -> None:
        self.write("rust/example.rs")
        stacked = self.commit()
        self.write("tests/scripts/runner.sh")
        self.git("add", "--", "tests/scripts/runner.sh")
        self.write("rust/example.rs", "unstaged change\n")
        result = self.fast(self.base)
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("code: 'rust/example.rs'", result.stderr)
        result = self.fast(stacked)
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_partial_commit_uses_the_index_supplied_by_git(self) -> None:
        self.write("rust/example.rs")
        runner = "tests/scripts/runner.sh"
        self.write(runner)
        self.git("add", "-A")
        index = str(self.root / ".git" / "partial-index")
        with mock.patch.dict(os.environ, {"GIT_INDEX_FILE": index}):
            self.git("read-tree", "HEAD")
            self.git("add", "--", runner)
            result = self.fast(self.base)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.fast(self.base).returncode, 1)

    def test_rename_and_staged_revert_use_the_net_diff(self) -> None:
        self.write("rust/example.rs")
        first = self.commit()
        runner = "tests/scripts/runner.sh"
        moved = "tests/scripts/moved.sh"
        self.write(runner)
        self.git("mv", "rust/example.rs", moved)
        self.git("add", "--", runner)
        result = self.fast(first)
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("code: 'rust/example.rs'", result.stderr)
        self.assertIn(f"infra: {moved!r}", result.stderr)
        self.git("rm", "-f", "--", moved)
        result = self.fast(self.base)
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_native_regression_and_documentation_remain_allowed(self) -> None:
        for path in (
            "clients/ios/DYApp/SearchView.swift",
            "clients/ios/UITests/SearchUITests.swift",
            "docs/fixture.md",
        ):
            self.write(path)
        self.git("add", "-A")
        result = self.fast(self.base)
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_staged_prototype_keeps_its_capture_inventory(self) -> None:
        inventory = "tests/scripts/prototype_screens.py"
        self.write(inventory, "raise RuntimeError\n")
        self.commit()
        prototype = "clients/android/prototype/index.html"
        self.write(prototype, "<p>Example</p>\n")
        self.git("add", "--", prototype)
        result = self.fast(self.base)
        self.assertEqual(result.returncode, 0, result.stderr)

        progress = "tests/scripts/prototype_progress.py"
        self.write(progress, "pass\n")
        self.git("add", "--", progress)
        result = self.fast(self.base)
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn(f"code: {inventory!r}", result.stderr)
        self.assertIn(f"infra: {progress!r}", result.stderr)

    def test_missing_and_ambiguous_bases_warn_without_blocking(self) -> None:
        tree = self.git("rev-parse", "HEAD^{tree}")
        left = self.git("commit-tree", tree, "-p", self.base, "-m", "left")
        right = self.git("commit-tree", tree, "-p", self.base, "-m", "right")
        head = self.git(
            "commit-tree", tree, "-p", left, "-p", right, "-m", "a"
        )
        other = self.git(
            "commit-tree", tree, "-p", right, "-p", left, "-m", "b"
        )
        self.git("checkout", "-q", "--detach", head)
        self.write("rust/example.rs")
        self.write("tests/scripts/runner.sh")
        self.git("add", "-A")
        for base in (None, "missing-local-ref", other):
            with self.subTest(base=base):
                result = self.fast(base)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertIn("WARN PR path scope", result.stderr)
                self.assertIn("code: 'rust/example.rs'", result.stderr)
                self.assertIn("DYAPP_PR_BASE", result.stderr)
                if base is not None:
                    self.assertIn("no usable local PR base", result.stderr)

    def test_diverged_base_does_not_count_base_changes(self) -> None:
        self.git("checkout", "-b", "base-branch")
        self.write(".github/workflows/ci.yml", "on: push\n")
        current_base = self.commit()
        self.git("checkout", "--detach", self.base)
        self.write("rust/example.rs", "fn main() {}\n")
        head = self.commit()
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            self.assertTrue(guard.check(current_base, head, now=NOW))
        self.assertIn("Changed paths: 1", output.getvalue())

    def test_script_with_code_fails(self) -> None:
        ok, _ = self.check(
            {
                "tests/scripts/entry.sh": "exit 0\n",
                "rust/example.rs": "fn main() {}\n",
            }
        )
        self.assertFalse(ok)

    def test_desktop_focus_can_keep_its_regression(self) -> None:
        ok, summary = self.check(
            {
                "clients/desktop/ui/style.css": "input { color: inherit; }\n",
                "tests/scripts/prototype_keyboard.py": "pass\n",
                "tests/scripts/prototype_keyboard_fixtures.py": "pass\n",
            }
        )
        self.assertTrue(ok, summary)
        ok, summary = self.check(
            {"tests/scripts/prototype_progress.py": "pass\n"}
        )
        self.assertFalse(ok, summary)

    def test_prototype_ui_can_keep_its_capture_inventory(self) -> None:
        files = {
            "clients/android/prototype/index.html": "<p>Example</p>\n",
            "tests/scripts/prototype_screens.py": "raise RuntimeError\n",
        }
        ok, summary = self.check(files)
        self.assertTrue(ok, summary)
        ok, summary = self.check(
            {**files, "tests/scripts/prototype_progress.py": "pass\n"}
        )
        self.assertFalse(ok, summary)
        self.assertIn(
            "Infrastructure changes need a separate pull request", summary
        )

    def test_desktop_prototype_can_keep_its_layout_regression(self) -> None:
        files = {
            "clients/desktop/prototype/index.html": "<p>Example</p>\n",
            "tests/scripts/check-layout.py": "pass\n",
            "tests/scripts/prototype-shots.py": "pass\n",
            "tests/test_layout.py": "pass\n",
        }
        ok, summary = self.check(files)
        self.assertTrue(ok, summary)
        ok, summary = self.check(
            {**files, "tests/scripts/ui-test.sh": "exit 0\n"}
        )
        self.assertFalse(ok, summary)

    def test_infrastructure_tooling_keeps_its_regression(self) -> None:
        files = {
            "tools/scripts/build-macos-client.py": "# macOS builder\n",
            "tools/scripts/docker-local.py": "# Docker launcher\n",
            "tools/scripts/release-checklist.py": "# release checklist\n",
            "tests/test_macos_bundle.py": "# macOS builder regression\n",
            "tests/test_test_runners.py": "# Docker launcher regression\n",
            "tests/test_release_checklist.py": "# regression\n",
            "tools/scripts/ci-setup.sh": "# CI setup\n",
            "tests/test_ci_setup.py": "# CI setup regression\n",
            "tools/scripts/check-hardening.py": "# hardening runner\n",
            "tests/test_android_hardening.py": "# hardening regression\n",
            ".github/workflows/android-visual.yml": "# visual runner\n",
            "tests/test_android_visual_producer.py": "# producer test\n",
        }
        self.assertTrue(self.check(files)[0])
        dependency_change = {"Cargo.toml": "[workspace]\n"}
        application_change = {"rust/example.rs": "fn main() {}\n"}
        self.assertFalse(self.check(files | dependency_change)[0])
        self.assertFalse(self.check(files | application_change)[0])

    def test_desktop_keyring_runner_keeps_its_regression(self) -> None:
        files = {
            "tests/scripts/desktop-smoke-native.py": "# runner\n",
            "tests/test_desktop_keyring_readiness.py": "# keyring test\n",
        }
        self.assertTrue(self.check(files)[0])
        neighbor = {"tests/test_desktop_keyring_other.py": "# unrelated\n"}
        self.assertFalse(self.check(files | neighbor)[0])

    def test_ci_summary_is_infrastructure(self) -> None:
        files = {
            ".github/workflows/ci.yml": "on: push\n",
            "tests/test_final_check_output.py": "# CI summary regression\n",
        }
        self.assertTrue(self.check(files)[0])
        dependency = {"Cargo.toml": "[workspace]\n"}
        application = {"rust/example.rs": "fn main() {}\n"}
        self.assertFalse(self.check(files | dependency)[0])
        self.assertFalse(self.check(files | application)[0])

    def test_android_pagination_runner_keeps_its_test_fixtures(self) -> None:
        android = "clients/android/app/src"
        tests = f"{android}/androidTest/kotlin/com/dyapp"
        files = {
            ".github/workflows/ci.yml": "on: push\n",
            f"{tests}/NetworkDraftTests.kt": "// network fixture\n",
            f"{tests}/SearchPaginationTests.kt": "// pagination test\n",
            "rust/client/examples/android_search_pages.rs": "// provider\n",
        }
        self.assertTrue(self.check(files)[0])
        screen = f"{android}/main/kotlin/com/dyapp/SearchScreen.kt"
        product = {screen: "// product\n"}
        self.assertFalse(self.check(files | product)[0])

    def test_ios_search_runner_keeps_its_test_fixtures(self) -> None:
        ui_tests = "clients/ios/UITests"
        files = {
            "tests/scripts/apple-test-in-ci.py": "# runner\n",
            f"{ui_tests}/LocalCollectionUITests.swift": "// network fixture\n",
            f"{ui_tests}/SearchUITests.swift": "// search test\n",
            f"{ui_tests}/Reveal.swift": "// control readiness\n",
            f"{ui_tests}/RevealViewport.swift": "// control geometry\n",
        }
        self.assertTrue(self.check(files)[0])
        for path in (
            "clients/ios/UITests/ProfileUITests.swift",
            "clients/ios/DYApp/SearchView.swift",
        ):
            with self.subTest(path=path):
                self.assertFalse(self.check(files | {path: "// other\n"})[0])

    def test_country_picker_keeps_its_native_regressions(self) -> None:
        files = {
            "clients/ios/DYApp/PlacePicker.swift": "// picker\n",
            "clients/ios/UITests/LocalCollectionUITests.swift": "// helper\n",
            "clients/ios/UITests/SearchUITests.swift": "// search\n",
            "clients/ios/UITests/ProfileUITests.swift": "// profile\n",
        }
        self.assertTrue(self.check(files)[0])
        self.assertFalse(
            self.check(files | {"tests/scripts/apple-test-in-ci.py": ""})[0]
        )

    def test_profile_interest_editor_keeps_its_search_regression(self) -> None:
        ui_tests = "clients/ios/UITests"
        files = {
            "clients/ios/DYApp/ProfileExtraFields.swift": "// editor\n",
            f"{ui_tests}/ProfileInterestUITests.swift": "// regression\n",
            f"{ui_tests}/SearchUITests.swift": "// editor fixture\n",
        }
        self.assertTrue(self.check(files)[0])
        self.assertFalse(
            self.check(files | {"tests/scripts/apple-test-in-ci.py": ""})[0]
        )

    def test_employer_editor_keeps_its_native_regressions(self) -> None:
        files = {
            "clients/ios/DYApp/SearchView.swift": "// editor\n",
            "clients/ios/UITests/SearchUITests.swift": "// search test\n",
            "clients/desktop/ui/search-employers.js": "// editor\n",
            "clients/desktop/ui-tests/main.js": "// search test\n",
        }
        self.assertTrue(self.check(files)[0])
        workflow = {".github/workflows/ci.yml": "on: push\n"}
        self.assertFalse(self.check(files | workflow)[0])

    def test_saved_profiles_keeps_its_native_pagination_regression(
        self,
    ) -> None:
        files = {
            "clients/desktop/ui/saved-profiles.js": "// saved profiles\n",
            "clients/desktop/ui-tests/names-actions-smoke.js": "// step\n",
            "clients/desktop/ui-tests/chats.js": "// smoke\n",
            "tests/scripts/desktop-smoke.py": "# runner\n",
        }
        self.assertTrue(self.check(files)[0])
        self.assertFalse(
            self.check(files | {"tests/scripts/desktop-smoke-native.py": ""})[
                0
            ]
        )
        self.assertFalse(
            self.check(
                {
                    "clients/desktop/ui/index.html": "<p>Saved profiles</p>\n",
                    "tests/scripts/desktop-smoke.py": "# other\n",
                }
            )[0]
        )

    def test_android_employer_editor_keeps_its_signed_search_fixture(
        self,
    ) -> None:
        android = "clients/android/app/src"
        editor = f"{android}/main/kotlin/com/dyapp/EmployerFilter.kt"
        regression = (
            f"{android}/androidTest/kotlin/com/dyapp/EmployerSearchTests.kt"
        )
        fixtures = {
            "rust/client/examples/android_search_pages.rs": "// fixture\n",
            "tests/scripts/android-test-in-container.sh": "# runner\n",
        }
        product = {editor: "// editor\n", regression: "// regression\n"}
        self.assertFalse(self.check({editor: "// editor\n"} | fixtures)[0])
        self.assertTrue(self.check(product | fixtures)[0])
        self.assertFalse(
            self.check(product | fixtures | {".github/workflows/ci.yml": ""})[
                0
            ]
        )

    def test_desktop_cache_runner_keeps_its_test_paths(self) -> None:
        tests = "clients/desktop/ui-tests"
        files = {
            "tests/scripts/desktop-smoke.py": "# runner\n",
            f"{tests}/chats.js": "// dispatch\n",
            f"{tests}/media-cache.js": "// cache smoke\n",
        }
        self.assertTrue(self.check(files)[0])
        for path in (
            f"{tests}/identity.js",
            "clients/desktop/ui/media-cache.js",
        ):
            with self.subTest(path=path):
                self.assertFalse(self.check(files | {path: "// other\n"})[0])

    def test_desktop_search_runner_keeps_its_test_entry_point(self) -> None:
        files = {
            "tests/scripts/desktop-smoke.py": "# runner\n",
            "clients/desktop/ui-tests/main.js": "// smoke dispatch\n",
        }
        self.assertTrue(self.check(files)[0])
        ok, text = self.check(
            files | {"clients/desktop/ui/search.js": "// production code\n"}
        )
        self.assertFalse(ok)
        self.assertIn("separate pull request", text)

    def test_desktop_profile_runner_keeps_its_test_paths(self) -> None:
        tests = "clients/desktop/ui-tests"
        files = {
            f"{tests}/main.js": "// dispatch\n",
            f"{tests}/criteria-modal.js": "// criteria smoke\n",
            f"{tests}/foundation.js": "// fixture state\n",
            f"{tests}/photos.js": "// photo smoke\n",
        }
        self.assertTrue(self.check(files)[0])
        self.assertFalse(
            self.check(files | {"clients/desktop/ui/profile-photos.js": ""})[0]
        )

    def test_debian_packaging_keeps_its_acceptance_script(self) -> None:
        files = {
            "packaging/debian/dyappd.service": "[Service]\n",
            "packaging/debian/postinst": "#!/bin/sh\n",
            "tests/scripts/deb-test.sh": "#!/bin/sh\n",
        }
        self.assertTrue(self.check(files)[0])
        ok, text = self.check(
            files | {"rust/bootstrap/src/main.rs": "fn main() {}\n"}
        )
        self.assertFalse(ok)
        self.assertIn("separate pull request", text)

    def test_desktop_readme_capture_keeps_its_test_paths(self) -> None:
        tests = "clients/desktop/ui-tests"
        files = {
            f"{tests}/main.js": "// dispatch\n",
            f"{tests}/mod.rs": "// test script registration\n",
            f"{tests}/readme-capture.js": "// capture fixture\n",
        }
        self.assertTrue(self.check(files)[0])
        self.assertFalse(
            self.check(files | {"clients/desktop/ui/search.js": ""})[0]
        )

    def test_android_readme_capture_keeps_its_fixture_with_the_runner(
        self,
    ) -> None:
        tests = "clients/android/app/src/androidTest/kotlin/com/dyapp"
        files = {
            f"{tests}/ReadmeVisualTests.kt": "",
            "tests/scripts/android-visual-capture.sh": "",
        }
        self.assertTrue(self.check(files)[0])
        self.assertFalse(self.check(files | {f"{tests}/OtherTests.kt": ""})[0])

    def test_infra_with_code_fails(self) -> None:
        ok, text = self.check(
            {
                ".github/workflows/ci.yml": "on: push\n",
                "rust/example.rs": "fn main() {}\n",
            }
        )
        self.assertFalse(ok)
        self.assertIn("separate pull request", text)

    def test_deps_with_code_passes(self) -> None:
        ok, _ = self.check(
            {
                "Cargo.toml": "[workspace]\n",
                "rust/example.rs": "fn main() {}\n",
            }
        )
        self.assertTrue(ok)

    def test_infra_with_deps_fails(self) -> None:
        ok, _ = self.check(
            {
                ".github/dependabot.yml": "version: 2\n",
                "Cargo.toml": "[workspace]\n",
            }
        )
        self.assertFalse(ok)

    def test_git_source_fails(self) -> None:
        ok, text = self.check(
            {"Cargo.lock": lock("git+https://example.com/repo")}
        )
        self.assertFalse(ok)
        self.assertIn("non-crates.io source", text)

    def test_old_lock_version_passes(self) -> None:
        old = NOW - dt.timedelta(days=30)
        ok, text = self.check({"Cargo.lock": lock()}, lambda *_: old)
        self.assertTrue(ok)
        self.assertIn("example 1.0.0", text)

    def test_infra_only_passes(self) -> None:
        ok, _ = self.check(
            {
                ".github/workflows/ci.yml": "on: push\n",
                "tests/test_pr_guard.py": "fixture\n",
            }
        )
        self.assertTrue(ok)

    def test_young_version_fails(self) -> None:
        young = NOW - dt.timedelta(days=1)
        ok, text = self.check({"Cargo.lock": lock()}, lambda *_: young)
        self.assertFalse(ok)
        self.assertIn("younger than 14 days", text)

    def test_unreachable_registry_fails(self) -> None:
        ok, text = self.check({"Cargo.lock": lock()}, OSError("unreachable"))
        self.assertFalse(ok)
        self.assertIn("cannot verify age", text)

    def test_staged_bytes_reject_opaque_content_in_both_hooks(self) -> None:
        path = self.root / "looks-like-text.txt"
        path.write_bytes(b"ordinary prefix" + b"x" * 70000 + b"\x00")
        self.git("add", "--", path.name)
        path.write_text("working copy is text")
        for beads in (False, True):
            with self.subTest(beads=beads):
                result = self.fast(self.base, beads=beads)
                self.assertEqual(result.returncode, 1)
                self.assertIn("Unverified binary blob", result.stderr)
                self.assertIn(path.name, result.stderr)

    def test_opaque_commit_is_rejected_after_tip_deletion(self) -> None:
        self.write(".gitattributes", "*.txt diff\n")
        path = self.root / "removed.txt"
        path.write_bytes(b"\xff\x00")
        self.commit()
        path.unlink()
        ok, summary = self.check({"README.md": "ordinary text\n"})
        self.assertFalse(ok)
        self.assertIn("removed.txt", summary)

    def test_base_attributes_and_lfs_mark_text_as_binary_bearing(self) -> None:
        self.write(".gitattributes", "*.raw binary\n")
        self.write("old.raw", "opaque fixture\n")
        self.base = self.commit()
        self.git("mv", "old.raw", "renamed.raw")
        ok, summary = self.check(
            {
                ".gitattributes": "*.raw diff\n",
                "pointer": "version https://git-lfs.github.com/spec/v1\n",
            }
        )
        self.assertFalse(ok)
        self.assertIn("renamed.raw", summary)
        self.assertIn("pointer", summary)

    def test_unchanged_legacy_binary_and_deletion_pass(self) -> None:
        self.write(".gitattributes", "*.raw binary\n")
        self.write("old.raw")
        self.write("obsolete.raw")
        self.base = self.commit()
        self.git("rm", "--", "obsolete.raw")
        ok, summary = self.check({"README.md": "ordinary UTF-8: café\n"})
        self.assertTrue(ok, summary)

    def test_guard_change_warns(self) -> None:
        ok, text = self.check({"tests/scripts/pr-guard.py": "changed\n"})
        self.assertTrue(ok)
        self.assertIn("changes the guard itself", text)


if __name__ == "__main__":
    unittest.main()
