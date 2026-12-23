"""Check the production job history parsed by the Android idle runner."""

from collections.abc import Callable, Iterator
from contextlib import contextmanager, ExitStack
import importlib.util
from pathlib import Path
import sys
from unittest import TestCase
from unittest.mock import Mock, call, patch

SPEC = importlib.util.spec_from_file_location(
    "android_mail_idle", Path(__file__).parent / "scripts/android-mail-idle.py"
)
assert SPEC is not None and SPEC.loader is not None
IDLE = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = IDLE
SPEC.loader.exec_module(IDLE)

DUMP = """Registered 2 jobs:
  JOB #u0a123/1: 80a94c com.dyapp/.MailJob
    JobInfo:
      Service: com.dyapp/.MailJob
      PERIODIC: interval=+15m0s0ms flex=+5m0s0ms
      PERSISTED
    Satisfied constraints: TIMING_DELAY CONNECTIVITY WITHIN_QUOTA [0x1]
    Run time: earliest=-4m59s0ms, latest=+1s7ms, original latest=+1s7ms
    Ready: false
  JOB #u0a123/2: 80a94d com.dyapp/.SearchOutboxJob
    Satisfied constraints: CONNECTIVITY
Job history:
  -1m00s123ms   START: #u0a123/2 com.dyapp/.SearchOutboxJob
  -3s000ms START-P: #u0a124/1 com.other/.MailJob
  -2s000ms START-P: #u0a123/1 com.dyapp/.MailJob
  -1s000ms    STOP: #u0a123/1 com.dyapp/.MailJob app called jobFinished
"""


class AndroidMailIdleTests(TestCase):
    def test_reads_only_the_production_job(self) -> None:
        job = IDLE.read_job(DUMP)
        self.assertAlmostEqual(job.latest, 1.007)
        self.assertEqual(job.events, ("START-P", "STOP"))
        self.assertEqual(
            job.constraints,
            {"TIMING_DELAY", "CONNECTIVITY", "WITHIN_QUOTA"},
        )

    def test_rejects_another_job_as_production_mail(self) -> None:
        dump = DUMP.replace("com.dyapp/.MailJob", "com.dyapp/.Other")
        with self.assertRaisesRegex(ValueError, "MailJob 1 is missing"):
            IDLE.read_job(dump)

    def test_rejects_missing_periodic_or_persisted_contract(self) -> None:
        for missing in ("PERIODIC:", "PERSISTED"):
            with self.subTest(missing=missing):
                with self.assertRaisesRegex(ValueError, "job evidence"):
                    IDLE.read_job(DUMP.replace(missing, "omitted"))

    def test_preserves_an_elapsed_scheduler_boundary(self) -> None:
        job = IDLE.read_job(DUMP.replace("latest=+1s7ms", "latest=-7ms"))
        self.assertAlmostEqual(job.latest, -0.007)

    def test_local_probe_restores_settings_after_policy_failure(self) -> None:
        settings = {"captive_portal_use_https": "1"}

        def run_shell(*args: str) -> str:
            if args[:2] == ("date", "+%s"):
                return "1700000000"
            if args[:2] == ("svc", "wifi"):
                return ""
            _, verb, _, key, *values = args
            if verb == "get":
                return settings.get(key, "null")
            if verb == "put":
                settings[key] = values[0]
            else:
                del settings[key]
            return ""

        with (
            patch.object(IDLE, "shell", side_effect=run_shell) as guest,
            patch.object(IDLE, "adb_command") as adb,
            patch.object(IDLE.time, "monotonic", return_value=100),
            self.assertRaisesRegex(RuntimeError, "policy failed"),
        ):
            with IDLE.validated_network() as renew_at:
                self.assertEqual(renew_at, 580)
                self.assertEqual(
                    settings["test_url_expiration_time"], "1700000540000"
                )
                self.assertEqual(
                    settings["test_captive_portal_http_url"],
                    "http://localhost:33449/dyapp-validated",
                )
                self.assertEqual(settings["captive_portal_use_https"], "0")
                raise RuntimeError("policy failed")

        self.assertEqual(settings, {"captive_portal_use_https": "1"})
        self.assertEqual(
            adb.call_args_list,
            [
                call("reverse", "--no-rebind", "tcp:33449", "tcp:33449"),
                call("reverse", "--remove", "tcp:33449"),
            ],
        )
        self.assertEqual(
            guest.call_args_list[-1], call("svc", "wifi", "enable")
        )

    def test_holds_policy_when_standby_rolls_the_due_window(
        self,
    ) -> None:
        pending = IDLE.Job(900, frozenset(), ())
        due = IDLE.Job(869, frozenset(), ())
        complete = IDLE.Job(
            899, frozenset({"CONNECTIVITY"}), ("START-P", "STOP-P")
        )
        order: list[str] = []

        def hold(_policy: str, _report: Path, stack: ExitStack) -> None:
            order.append("hold")
            stack.callback(order.append, "release")

        @contextmanager
        def validated_network() -> Iterator[float]:
            order.append("validated")
            yield 480
            order.append("network-restored")

        def check_validation(_report: Path, label: str) -> None:
            order.append(f"validated:{label}")

        def job_at(
            _report: Path,
            label: str,
            check: Callable[[object], bool],
            _timeout: float,
        ) -> object:
            order.append(label)
            self.assertEqual(label, "after-idle")
            result = complete
            self.assertTrue(check(result))
            return result

        with (
            patch.object(IDLE, "hold", side_effect=hold),
            patch.object(IDLE, "validated_network", validated_network),
            patch.object(
                IDLE, "await_validated_network", side_effect=check_validation
            ),
            patch.object(
                IDLE, "snapshot", side_effect=[pending, pending, due]
            ) as read,
            patch.object(IDLE, "enforce_background"),
            patch.object(IDLE, "await_job", side_effect=job_at),
            patch.object(IDLE, "is_held", return_value=True),
            patch.object(IDLE, "await_policy"),
            patch.object(IDLE, "renew_probe_url"),
            patch.object(IDLE, "wait_for_job_window") as wait,
        ):
            IDLE.verify_policy("doze", Path("reports"))

        wait.assert_called_once_with(900, 480)
        self.assertEqual(
            read.call_args_list[-1], call(Path("reports"), "idle-due")
        )
        self.assertEqual(
            order,
            [
                "hold",
                "validated",
                "validated:idle-entered",
                "validated:idle-due",
                "release",
                "after-idle",
                "network-restored",
            ],
        )

    def test_renews_probe_before_observed_job_deadline(self) -> None:
        waiting = Mock()
        with (
            patch.object(IDLE.time, "monotonic", side_effect=(100, 100, 580)),
            patch.object(IDLE.threading, "Event", return_value=waiting),
            patch.object(IDLE, "renew_probe_url", return_value=1060) as renew,
        ):
            IDLE.wait_for_job_window(900, 580)

        renew.assert_called_once_with()
        self.assertEqual(waiting.wait.call_args_list, [call(480), call(420)])
