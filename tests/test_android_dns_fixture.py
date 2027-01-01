"""Controlled DNS packet tests for the native Android resolver fixture."""

import importlib.util
from pathlib import Path
import struct
import unittest

SCRIPT = Path(__file__).parent / "scripts" / "android_dns_fixture.py"
SPEC = importlib.util.spec_from_file_location("android_dns_fixture", SCRIPT)
assert SPEC is not None and SPEC.loader is not None
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


def query(hostname: str, query_type: int) -> bytes:
    """Build one standard-query packet for the fixture parser."""
    labels = b"".join(
        bytes([len(label)]) + label.encode("ascii")
        for label in hostname.split(".")
    )
    return (
        struct.pack("!HHHHHH", 0x1234, 0x0100, 1, 0, 0, 0)
        + labels
        + b"\0"
        + struct.pack("!HH", query_type, 1)
    )


class AndroidDnsFixtureTests(unittest.TestCase):
    def test_a_query_returns_the_controlled_host_address(self) -> None:
        response = MODULE.answer(query("dyapp.test", 1))
        self.assertEqual(response[:2], b"\x12\x34")
        self.assertEqual(struct.unpack("!H", response[6:8])[0], 1)
        self.assertEqual(response[-4:], bytes([10, 0, 2, 2]))

    def test_aaaa_query_is_empty_without_masking_the_a_answer(self) -> None:
        response = MODULE.answer(query("dyapp.test", 28))
        self.assertEqual(response[3], 0x80)
        self.assertEqual(struct.unpack("!H", response[6:8])[0], 0)

    def test_foreign_hostname_fails_closed(self) -> None:
        response = MODULE.answer(query("example.org", 1))
        self.assertEqual(response[3], 0x82)
        self.assertEqual(struct.unpack("!H", response[6:8])[0], 0)


if __name__ == "__main__":
    unittest.main()
