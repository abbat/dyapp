"""Exercise Android release package gates without Gradle or an SDK install."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
import zipfile

from test_android_hardening import shared_elf

ROOT = Path(__file__).resolve().parents[1]


class AndroidReleaseRunner(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory(dir=ROOT / "build")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.scripts = self.root / "tools/scripts"
        shutil.copytree(
            ROOT / "tools/scripts",
            self.scripts,
            ignore=shutil.ignore_patterns("__pycache__"),
        )
        (self.root / "clients/android").mkdir(parents=True)
        (self.scripts / "android_release_environment.py").write_text(
            "# Prepared package fixture: no Gradle or compiler is run.\n"
        )
        self.reports = self.root / "reports"
        self.receipt = self.root / "zipalign-args.json"
        self.sdk = self.root / "sdk"
        self.tool = self.sdk / "build-tools/36.0.0/zipalign"
        self.tool.parent.mkdir(parents=True)
        self.tool.write_text(
            "#!/usr/bin/env python3\n"
            "import json, os, pathlib, sys\n"
            "receipt = pathlib.Path(os.environ['ALIGN_RECEIPT'])\n"
            "receipt.write_text(json.dumps(sys.argv[1:]))\n"
            "sys.exit(int(os.environ['ALIGN_STATUS']))\n"
        )
        self.tool.chmod(0o755)

    def package(self, kind: str, bad_jni: bool = False) -> Path:
        suffix = (
            "apk/release/app-release-unsigned.apk"
            if kind == "apk"
            else "bundle/release/app-release.aab"
        )
        path = self.root / "build/android/app/outputs" / suffix
        path.parent.mkdir(parents=True, exist_ok=True)
        prefix = "" if kind == "apk" else "base/"
        manifest = (
            "AndroidManifest.xml"
            if kind == "apk"
            else "base/manifest/AndroidManifest.xml"
        )
        dex = "classes.dex" if kind == "apk" else "base/dex/classes.dex"
        with zipfile.ZipFile(path, "w") as archive:
            archive.writestr(manifest, b"manifest")
            archive.writestr(dex, b"dex")
            for abi, machine in (("arm64-v8a", 183), ("x86_64", 62)):
                archive.writestr(
                    f"{prefix}lib/{abi}/libdyapp_ffi.so",
                    shared_elf(machine=machine),
                )
            archive.writestr(
                f"{prefix}lib/x86_64/libjnidispatch.so",
                shared_elf(
                    names=[b"__memcpy_chk"]
                    if bad_jni
                    else [b"__stack_chk_fail", b"__memcpy_chk"]
                ),
            )
        return path

    def run_release(
        self, alignment_status: int = 0
    ) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [
                "bash",
                str(self.scripts / "build-android-release.sh"),
                "--raw",
                str(self.reports),
            ],
            env={
                **os.environ,
                "ANDROID_SDK_ROOT": str(self.sdk),
                "DYAPP_CHECK_LOG_DIR": str(self.reports / "check-output"),
                "ALIGN_RECEIPT": str(self.receipt),
                "ALIGN_STATUS": str(alignment_status),
            },
            capture_output=True,
            text=True,
            check=False,
            timeout=30,
        )

    def require_no_export(self) -> None:
        self.assertFalse((self.reports / "app-release-unsigned.apk").exists())
        self.assertFalse((self.reports / "app-release.aab").exists())

    def test_verified_packages_export_only_after_alignment(self) -> None:
        apk = self.package("apk")
        aab = self.package("aab")
        result = self.run_release()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(
            json.loads(self.receipt.read_text()),
            ["-c", "-P", "16", "4", str(apk)],
        )
        self.assertEqual(
            (self.reports / apk.name).read_bytes(), apk.read_bytes()
        )
        self.assertEqual(
            (self.reports / aab.name).read_bytes(), aab.read_bytes()
        )

    def test_noncompliant_dependency_never_reaches_alignment_or_export(
        self,
    ) -> None:
        self.package("apk", bad_jni=True)
        self.package("aab")
        result = self.run_release()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("libjnidispatch.so", result.stdout + result.stderr)
        self.assertFalse(self.receipt.exists())
        self.require_no_export()

    def test_alignment_failure_prevents_both_exports(self) -> None:
        self.package("apk")
        self.package("aab")
        result = self.run_release(alignment_status=7)
        self.assertEqual(result.returncode, 7, result.stdout + result.stderr)
        self.assertTrue(self.receipt.exists())
        self.require_no_export()

    def test_nonexecutable_alignment_tool_cannot_export(self) -> None:
        self.package("apk")
        self.package("aab")
        self.tool.chmod(0o644)
        result = self.run_release()
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(self.receipt.exists())
        self.require_no_export()


class AndroidSignedInstall(unittest.TestCase):
    resources = (
        "mipmap/ic_launcher",
        "drawable/ic_launcher_background",
        "drawable/ic_launcher_foreground",
        "drawable/ic_launcher_monochrome",
    )

    def setUp(self) -> None:
        temporary = tempfile.TemporaryDirectory(dir=ROOT / "build")
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.calls = self.root / "adb-arguments"
        self.table = self.root / "resources"
        self.command("bin/apkanalyzer", "echo 'com.dyapp 2 0.0.2'\n")
        self.command(
            "sdk/build-tools/36.0.0/aapt2",
            '[[ "$*" == "dump resources candidate.apk" ]]\n'
            'cat "$RESOURCE_TABLE"\n',
        )
        self.command(
            "bin/adb",
            'printf "%s\\n" "$*" >>"$ADB_CALLS"\n'
            '[[ "$1" == -s && "$2" == fixture-device ]]\n'
            "shift 2\n"
            'case "$*" in\n'
            '    "shell getprop ro.build.version.sdk")\n'
            '        printf "%s\\r\\n" "$FIXTURE_DEVICE_SDK" ;;\n'
            '    "shell pm list packages com.dyapp" | '
            '"install --no-streaming candidate.apk") ;;\n'
            '    "shell dumpsys package com.dyapp")\n'
            '        printf "%s\\n" "versionCode=2" "versionName=0.0.2" ;;\n'
            '    "shell am start -W -n com.dyapp/com.dyapp.MainActivity")\n'
            '        printf "%s\\n" "Status: ok" '
            '"Activity: com.dyapp/.MainActivity" ;;\n'
            '    "shell uiautomator dump "*)\n'
            "        package=com.android.systemui\n"
            '        marker="$ADB_CALLS.seen"\n'
            '        if [[ -e "$marker" ]]; then package=com.dyapp; fi\n'
            '        touch "$marker"\n'
            """        printf '<node text="%s" package="%s" />\\n' """
            '"Protect the app" "$package" ;;\n'
            "    *) exit 2 ;;\n"
            "esac\n",
        )

    def command(self, relative: str, script: str) -> None:
        path = self.root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("#!/usr/bin/env bash\nset -euo pipefail\n" + script)
        path.chmod(0o755)

    def verify_install(
        self, missing: str | None = None, device_sdk: str = "31"
    ) -> subprocess.CompletedProcess[str]:
        rows = []
        for index, resource in enumerate(self.resources):
            name = resource if resource != missing else f"{resource}_other"
            prefix = "com.dyapp:" if index % 2 == 0 else ""
            rows.append(f"    resource 0x7f0100{index:02x} {prefix}{name}\n")
        self.table.write_text("".join(rows))
        return subprocess.run(
            [
                "bash",
                str(ROOT / "tests/scripts/android-signed-install.sh"),
                "candidate.apk",
                "0.0.2",
                "31",
            ],
            cwd=self.root,
            env={
                **os.environ,
                "PATH": f"{self.root / 'bin'}{os.pathsep}{os.environ['PATH']}",
                "ANDROID_SDK_ROOT": str(self.root / "sdk"),
                "ANDROID_SERIAL": "fixture-device",
                "FIXTURE_DEVICE_SDK": device_sdk,
                "RESOURCE_TABLE": str(self.table),
                "ADB_CALLS": str(self.calls),
            },
            capture_output=True,
            text=True,
            check=False,
            timeout=30,
        )

    def test_missing_resource_prevents_device_commands(self) -> None:
        for missing in self.resources:
            with self.subTest(missing=missing):
                result = self.verify_install(missing)
                self.assertEqual(
                    result.returncode, 1, result.stdout + result.stderr
                )
                self.assertIn(
                    f"missing launcher resource {missing}\n", result.stderr
                )
                self.assertFalse(self.calls.exists())

    def test_wrong_emulator_api_refuses_before_install(self) -> None:
        result = self.verify_install(device_sdk="34")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("expected emulator API 31, got 34", result.stderr)
        self.assertEqual(
            self.calls.read_text().splitlines(),
            ["-s fixture-device shell getprop ro.build.version.sdk"],
        )

    def test_complete_launcher_resources_allow_install_and_launch(
        self,
    ) -> None:
        result = self.verify_install()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn(
            "Android release reached first-run lock setup", result.stdout
        )
        hierarchy = "/data/local/tmp/dyapp-release-startup.xml"
        dump = (
            f"-s fixture-device shell uiautomator dump {hierarchy} >/dev/null"
            f" && cat {hierarchy}"
        )
        self.assertEqual(
            self.calls.read_text().splitlines(),
            [
                "-s fixture-device shell getprop ro.build.version.sdk",
                "-s fixture-device shell pm list packages com.dyapp",
                "-s fixture-device install --no-streaming candidate.apk",
                "-s fixture-device shell dumpsys package com.dyapp",
                " ".join(
                    (
                        "-s fixture-device shell am start -W -n",
                        "com.dyapp/com.dyapp.MainActivity",
                    )
                ),
                dump,
                dump,
            ],
        )


if __name__ == "__main__":
    unittest.main()
