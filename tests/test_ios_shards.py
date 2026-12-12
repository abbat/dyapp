"""Verify the Launch shard keeps the isolated test owners and deadline."""

import os
import unittest
from unittest.mock import patch

from apple_simulator_bundle import (
    IOS_ALTERED_LINK_TEST,
    IOS_ISOLATED_TESTS,
    test_selection,
)


class IosShards(unittest.TestCase):
    def test_launch_and_main_do_not_duplicate_the_launch_suite(self) -> None:
        launch = "DYAppUITests/LaunchTests"
        env = {"DYAPP_IOS_TEST_DEADLINE": "5000"}
        with patch.dict(os.environ, {**env, "DYAPP_IOS_SHARD": "launch"}):
            first_receive = IOS_ISOLATED_TESTS["first-run-receive"]
            self.assertEqual(
                test_selection("ios", None),
                (
                    [
                        f"-only-testing:{launch}",
                        f"-skip-testing:{first_receive}",
                        f"-skip-testing:{IOS_ALTERED_LINK_TEST}",
                    ],
                    "5000",
                ),
            )
        with patch.dict(os.environ, {**env, "DYAPP_IOS_SHARD": "main"}):
            selection, deadline = test_selection("ios", None)
            self.assertIn(f"-skip-testing:{launch}", selection)
            self.assertEqual(deadline, "4040")
