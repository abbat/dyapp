"""Only verified CI-owned keyring readiness admits a desktop smoke case."""

import os
from pathlib import Path
import runpy
import subprocess
from unittest import TestCase, main, mock

NATIVE = runpy.run_path(
    str(Path(__file__).parent / "scripts/desktop-smoke-native.py")
)


def result(state: str, code: int = 0) -> subprocess.CompletedProcess[str]:
    return subprocess.CompletedProcess(
        [], code, state, "controlled probe error"
    )


class KeyringReadiness(TestCase):
    def test_unowned_provider_is_never_probed_or_replaced(self) -> None:
        with (
            mock.patch.dict(os.environ, {}, clear=True),
            mock.patch("subprocess.run") as run,
        ):
            NATIVE["unlock_keyring"]()
            run.assert_not_called()

    def test_healthy_provider_is_only_read(self) -> None:
        with (
            mock.patch.dict(os.environ, DYAPP_TEST_SECRET_SERVICE="1"),
            mock.patch(
                "subprocess.run", return_value=result("b false")
            ) as run,
        ):
            NATIVE["unlock_keyring"]()
            self.assertEqual(run.call_count, 1)
            self.assertEqual(run.call_args.args[0][0], "busctl")

    def test_failed_or_unknown_probe_cannot_admit_ui(self) -> None:
        for responses in (
            [result("", 1), result("b true")],
            [result("", 1), result("", 1)],
            [result("unknown")],
        ):
            with (
                self.subTest(responses=responses),
                mock.patch.dict(os.environ, DYAPP_TEST_SECRET_SERVICE="1"),
                mock.patch("subprocess.run", side_effect=responses) as run,
            ):
                with self.assertRaisesRegex(
                    RuntimeError, "readiness probe failed"
                ):
                    NATIVE["unlock_keyring"]()
                self.assertEqual(run.call_count, len(responses))

    def test_disconnected_provider_requires_owner_check_and_readback(
        self,
    ) -> None:
        disconnected = subprocess.CompletedProcess(
            [],
            1,
            "",
            "Message recipient disconnected from message bus without replying",
        )
        for readback in (
            [result("b false")],
            [disconnected, result("b false")],
        ):
            with (
                self.subTest(readback=readback),
                mock.patch.dict(os.environ, DYAPP_TEST_SECRET_SERVICE="1"),
                mock.patch(
                    "subprocess.run",
                    side_effect=[
                        disconnected,
                        result("b false"),
                        result(""),
                        result(""),
                        *readback,
                    ],
                ) as run,
            ):
                if len(readback) == 1:
                    NATIVE["unlock_keyring"]()
                else:
                    with self.assertRaisesRegex(
                        RuntimeError, "unlocked collection"
                    ):
                        NATIVE["unlock_keyring"]()
                self.assertIn("NameHasOwner", run.call_args_list[1].args[0])
                start = run.call_args_list[2]
                self.assertEqual(
                    start.args[0],
                    [
                        "gnome-keyring-daemon",
                        "--unlock",
                        "--components=secrets",
                    ],
                )
                self.assertTrue(start.kwargs["check"])
                self.assertEqual(
                    run.call_args_list[3].args[0][:2], ["gdbus", "wait"]
                )
                self.assertEqual(run.call_count, 4 + len(readback))

    def test_locked_provider_requires_successful_replacement_and_readback(
        self,
    ) -> None:
        with (
            mock.patch.dict(os.environ, DYAPP_TEST_SECRET_SERVICE="1"),
            mock.patch(
                "subprocess.run",
                side_effect=[
                    result("b true"),
                    result(""),
                    result(""),
                    result("b false"),
                ],
            ) as run,
        ):
            NATIVE["unlock_keyring"]()
            self.assertEqual(run.call_count, 4)
            self.assertTrue(run.call_args_list[1].kwargs["check"])
            self.assertTrue(run.call_args_list[2].kwargs["check"])
        with (
            mock.patch.dict(os.environ, DYAPP_TEST_SECRET_SERVICE="1"),
            mock.patch(
                "subprocess.run",
                side_effect=[
                    result("b true"),
                    result(""),
                    result(""),
                    result("b true"),
                ],
            ),
        ):
            with self.assertRaisesRegex(RuntimeError, "unlocked collection"):
                NATIVE["unlock_keyring"]()

    def test_replacement_process_failure_is_not_ignored(self) -> None:
        with (
            mock.patch.dict(os.environ, DYAPP_TEST_SECRET_SERVICE="1"),
            mock.patch(
                "subprocess.run",
                side_effect=[
                    result("b true"),
                    subprocess.CalledProcessError(1, ["gnome-keyring-daemon"]),
                ],
            ),
        ):
            with self.assertRaises(subprocess.CalledProcessError):
                NATIVE["unlock_keyring"]()


if __name__ == "__main__":
    main()
