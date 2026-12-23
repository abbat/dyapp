"""Direct-main delivery and external-review policy regressions."""

from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]


class DeliveryPolicyTests(unittest.TestCase):
    def read(self, path: str) -> str:
        return (ROOT / path).read_text()

    def test_authorized_direct_push_is_not_a_release_only_bypass(self) -> None:
        project = self.read("docs/agents/project.md")
        self.assertIn("maintainer-authorized fast-forward push", project)
        self.assertIn("pending or red CI", project)
        for name in (
            "docs/development/git-conventions.md",
            "docs/development/pr-review.md",
            "docs/decisions/0021-ai-review-human-merge.md",
            "docs/security/threat-model.md",
        ):
            with self.subTest(name=name):
                self.assertNotIn(
                    "until the first public release", self.read(name)
                )
        self.assertNotIn(
            "`main` requires pull requests and green checks",
            self.read("docs/development/git-conventions.md"),
        )

    def test_external_pr_and_release_checks_remain_required(self) -> None:
        review = self.read("docs/development/pr-review.md")
        self.assertIn(
            "Require green CI on the current integration candidate", review
        )
        self.assertIn("gh pr merge --match-head-commit", review)
        deployment = self.read("docs/operations/deployment.md")
        self.assertIn("protected release approval", deployment)

    def test_scorecard_branch_protection_remains_advisory(self) -> None:
        assurance = self.read("docs/security/assurance.md")
        self.assertIn("accepted advisory result", assurance)
        self.assertIn("not an invalid report", assurance)


if __name__ == "__main__":
    unittest.main()
