"""The bootstrap node rejects parallel production REST and gRPC services."""

import importlib.util
import unittest
from pathlib import Path

ROOT = Path(__file__).parents[1]
SCRIPT = ROOT / "tests/scripts/check-node-service.py"
SPEC = importlib.util.spec_from_file_location("node_service", SCRIPT)
assert SPEC is not None and SPEC.loader is not None
CHECK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECK)


class NodeService(unittest.TestCase):
    def test_framework_and_raw_listeners_fail(self) -> None:
        samples = (
            "use axum::Router; let app = Router::new();",
            "tonic::transport::Server::builder();",
            "use tokio::net::TcpListener;",
        )
        for source in samples:
            with self.subTest(source=source):
                path = ROOT / "rust/bootstrap/src/service/rest.rs"
                self.assertEqual(len(CHECK.findings(path, source)), 1)

    def test_operational_and_test_listeners_pass(self) -> None:
        self.assertNotIn(CHECK.OPERATIONAL_LISTENER, CHECK.source_files())
        test_path = ROOT / "rust/bootstrap/src/bin/dyappd/tests.rs"
        self.assertNotIn(test_path, CHECK.source_files())

    def test_comments_strings_and_turn_credentials_pass(self) -> None:
        source = """// TURN REST credentials, not a gRPC listener.
let reason = "axum is not used here";
use tokio::net::TcpStream;"""
        path = ROOT / "rust/bootstrap/src/service/helpers.rs"
        self.assertEqual(CHECK.findings(path, source), [])

    def test_production_web_dependencies_fail_but_test_fixtures_pass(
        self,
    ) -> None:
        production = '[dependencies]\naxum = "0.8"\n'
        fixtures = '[dev-dependencies]\ntonic = "0.12"\n'
        self.assertEqual(len(CHECK.manifest_findings(production)), 1)
        self.assertEqual(CHECK.manifest_findings(fixtures), [])


if __name__ == "__main__":
    unittest.main()
