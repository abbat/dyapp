"""Release simulator test products must permit testable imports."""

import importlib.util
from pathlib import Path
from unittest import TestCase, main
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "apple_test_in_ci", ROOT / "tests/scripts/apple-test-in-ci.py"
)
assert SPEC is not None and SPEC.loader is not None
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)
FLAGS = "OTHER_SWIFT_FLAGS=$(inherited) -enable-testing -DIOS_UI_TESTING"


class AppleTestInCiTests(TestCase):
    def test_release_build_for_testing_enables_testability(self) -> None:
        with patch.dict(MODULE.os.environ, {"DYAPP_IOS_BUILD_ONLY": "1"}):
            with patch.object(MODULE, "run") as run:
                with patch.object(MODULE, "build_local_node"):
                    with patch.object(MODULE.shutil, "copy2"):
                        result = MODULE.prepare_ios(
                            [],
                            ROOT / "build",
                            ROOT / "build",
                            None,
                            "startup-budget",
                        )
        self.assertIsNone(result)
        command = run.call_args.args[0]
        self.assertIn("ENABLE_TESTING=YES", command)
        self.assertIn(FLAGS, command)
        self.assertIn("build-for-testing", command)


if __name__ == "__main__":
    main()
