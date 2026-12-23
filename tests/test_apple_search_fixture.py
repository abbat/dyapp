"""Loopback fixture port ownership regressions."""

import unittest

from apple_search_fixture import SCENARIOS
from mailbox_refusal_fixture import PORT as MAILBOX_REFUSAL_PORT


class AppleSearchFixtureTests(unittest.TestCase):
    def test_provider_ports_are_unique_and_do_not_overlap_mailbox_refusal(
        self,
    ) -> None:
        ports = list(SCENARIOS.values())
        self.assertEqual(len(ports), len(set(ports)))
        self.assertNotIn(MAILBOX_REFUSAL_PORT, ports)


if __name__ == "__main__":
    unittest.main()
