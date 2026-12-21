"""Keep the reusable Core workflow's result gate fail-closed."""

import itertools
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

import yaml


ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "tests/scripts/check-core-ci-results.py"
JOBS = {
    "quality": "quality",
    "build": "core",
    "mutants": "mutants",
    "fuzz": "fuzz",
}


class CoreResults(unittest.TestCase):
    def run_gate(
        self, selection: object, results: object
    ) -> subprocess.CompletedProcess[str]:
        env = dict(os.environ)
        env.pop("CORE_SELECTION", None)
        env.pop("CORE_RESULTS", None)
        if selection is not None:
            env["CORE_SELECTION"] = json.dumps(selection)
        if results is not None:
            env["CORE_RESULTS"] = json.dumps(results)
        build = ROOT / "build"
        build.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=build) as logs:
            env["DYAPP_CHECK_LOG_DIR"] = logs
            return subprocess.run(
                [sys.executable, "-B", str(SCRIPT)],
                cwd=ROOT,
                env=env,
                capture_output=True,
                text=True,
                check=False,
                timeout=10,
            )

    def test_exact_results_succeed_for_every_nonempty_selection(self) -> None:
        for enabled in itertools.product((False, True), repeat=len(JOBS)):
            if not any(enabled):
                continue
            selection = dict(zip(JOBS, enabled, strict=True))
            results = {
                job: {"result": "success" if selection[name] else "skipped"}
                for name, job in JOBS.items()
            }
            with self.subTest(selection=selection):
                result = self.run_gate(selection, results)
                self.assertEqual(result.returncode, 0, result.stdout)
                self.assertEqual(result.stdout, "OK ci-results\n")

    def test_gate_rejects_bad_selection_or_inventory(self) -> None:
        selection = {name: name == "build" for name in JOBS}
        results = {
            job: {"result": "success" if job == "core" else "skipped"}
            for job in JOBS.values()
        }
        errors: tuple[tuple[object, object, str], ...] = (
            (None, results, "CORE_SELECTION"),
            (selection, None, "CORE_RESULTS"),
            ({}, results, "invalid Core selection"),
            (
                {name: False for name in JOBS},
                results,
                "invalid Core selection",
            ),
            (dict(selection, extra=False), results, "invalid Core selection"),
            (dict(selection, build="true"), results, "invalid Core selection"),
            (selection, {}, "invalid Core job inventory"),
            (
                selection,
                {
                    job: value
                    for job, value in results.items()
                    if job != "core"
                },
                "invalid Core job inventory",
            ),
            (selection, dict(results, extra={}), "invalid Core job inventory"),
            (selection, dict(results, core={}), "core: None"),
            (
                selection,
                dict(results, quality={"result": "success"}),
                "expected skipped",
            ),
        )
        for inputs, inventory, message in errors:
            with self.subTest(
                message=message, inputs=inputs, inventory=inventory
            ):
                result = self.run_gate(inputs, inventory)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn(message, result.stdout)

    def test_selected_job_must_succeed(self) -> None:
        selection = dict.fromkeys(JOBS, True)
        passed = {job: {"result": "success"} for job in JOBS.values()}
        for status in ("failure", "cancelled", "skipped"):
            for job in JOBS.values():
                with self.subTest(job=job, status=status):
                    results = passed | {job: {"result": status}}
                    result = self.run_gate(selection, results)
                    self.assertNotEqual(result.returncode, 0)
                    self.assertIn(
                        f"{job}: {status!r}, expected success", result.stdout
                    )

    def test_reusable_job_wiring_runs_the_gate_after_all_children(
        self,
    ) -> None:
        path = ROOT / ".github/workflows/ci-base.yml"
        workflow = yaml.load(path.read_text(), Loader=yaml.BaseLoader)
        inputs = workflow["on"]["workflow_call"]["inputs"]
        self.assertEqual(
            inputs,
            {name: {"type": "boolean", "default": "true"} for name in JOBS},
        )
        jobs = workflow["jobs"]
        self.assertCountEqual(jobs, [*JOBS.values(), "summary"])
        for name, job in JOBS.items():
            condition = f"inputs.{name}"
            if name == "mutants":
                condition += " || inputs.mutation_base != ''"
            self.assertEqual(jobs[job]["if"], condition)
            self.assertNotIn("continue-on-error", jobs[job])
        summary = jobs["summary"]
        self.assertCountEqual(summary["needs"], JOBS.values())
        self.assertEqual(
            summary["if"], "always() && inputs.mutation_base == ''"
        )
        check = summary["steps"][1]
        self.assertEqual(
            check["run"], "python3 -B tests/scripts/check-core-ci-results.py"
        )
        self.assertEqual(
            check["env"],
            {
                "CORE_SELECTION": "${{ toJSON(inputs) }}",
                "CORE_RESULTS": "${{ toJSON(needs) }}",
            },
        )

    def test_manual_mutants_pin_the_original_range(self) -> None:
        path = ROOT / ".github/workflows/ci-base.yml"
        workflow = yaml.load(path.read_text(), Loader=yaml.BaseLoader)
        manual = workflow["on"]["workflow_dispatch"]["inputs"]
        self.assertEqual(set(manual), {"mutation_base"})
        self.assertEqual(manual["mutation_base"]["required"], "true")
        steps = workflow["jobs"]["mutants"]["steps"]
        guard = next(
            step for step in steps if step.get("env", {}).get("REQUESTED_BASE")
        )
        self.assertIn('test "$GITHUB_REF" = refs/heads/main', guard["run"])
        ancestor = 'git merge-base --is-ancestor "$REQUESTED_BASE"'
        self.assertIn(ancestor, guard["run"])
        self.assertIn("build/mutation-range.txt", guard["run"])
        command = next(step for step in steps if step.get("name") == "mutants")
        self.assertEqual(
            command["env"]["MUTANTS_BASE"],
            "${{ inputs.mutation_base || github.event.pull_request.base.sha "
            "|| github.event.before }}",
        )


if __name__ == "__main__":
    unittest.main()
