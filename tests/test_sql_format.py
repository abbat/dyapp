"""Dynamic SQL needs a local reviewed reason; bound values need none."""

import importlib.util
import unittest
from pathlib import Path

ROOT = Path(__file__).parents[1]
SCRIPT = ROOT / "tests/scripts/check-sql-format.py"
SPEC = importlib.util.spec_from_file_location("sql_format", SCRIPT)
assert SPEC is not None and SPEC.loader is not None
CHECK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECK)
PATH = ROOT / "rust/client/src/example.rs"


class SqlFormat(unittest.TestCase):
    def test_runtime_interpolation_fails_with_statement_and_contract(
        self,
    ) -> None:
        source = """db.execute(&format!(
    "DELETE FROM `messages` WHERE `id` = {message_id}"
), []);"""
        errors = CHECK.findings(PATH, source)
        self.assertEqual(len(errors), 1)
        self.assertIn("example.rs:1", errors[0])
        self.assertIn("DELETE FROM", errors[0])
        self.assertIn(CHECK.CONTRACT, errors[0])

    def test_constant_fragment_and_computed_integer_reasons_pass(self) -> None:
        source = """// sql-format: table is selected from two literals above.
db.execute(&format!("DELETE FROM `{table}` WHERE `id` = ?"), [id]);
// sql-format: incremental_vacuum requires a computed integer.
run(&format!("PRAGMA incremental_vacuum({})", pages.max(1)));"""
        self.assertEqual(CHECK.findings(PATH, source), [])

    def test_bound_values_non_sql_and_plain_sql_are_ignored(self) -> None:
        source = """db.execute("DELETE FROM `messages` WHERE `id` = ?1", [id]);
format!("{{protocol=\"{protocol}\"}}");
let statement = "SELECT * FROM `messages` WHERE `id` = ?1";"""
        self.assertEqual(CHECK.findings(PATH, source), [])

    def test_multiline_dynamic_sql_is_detected(self) -> None:
        source = """db.execute_batch(&format!(
    "PRAGMA journal_mode = WAL; \
     PRAGMA journal_size_limit = {limit}; {}",
    schema.concat()
));"""
        self.assertEqual(len(CHECK.findings(PATH, source)), 1)

    def test_annotations_cannot_be_reused_by_nearby_calls(self) -> None:
        source = """// sql-format: reviewed constant.
let first = format!("DELETE FROM `a` WHERE `id` = ?");
let second = format!("DELETE FROM `b` WHERE `id` = {id}");"""
        result = CHECK.findings(PATH, source)
        self.assertEqual(len(result), 1)
        self.assertIn("example.rs:3", result[0])

    def test_many_adjacent_comments_are_consumed_once(self) -> None:
        prefix = "/* comment */" * 100
        self.assertEqual(
            CHECK.findings(PATH, f'format!(r#"{prefix} prose"#)'), []
        )
        self.assertEqual(
            len(CHECK.findings(PATH, f'format!(r#"{prefix} SELECT 1"#)')), 1
        )

    def test_raw_and_concatenated_templates_are_reviewed(self) -> None:
        samples = (
            'format!{r#"/* SQL comment */ SELECT `{column}` FROM `peers`"#}',
            'format!(concat!("INSERT INTO `{table}` ", "VALUES (?1)"))',
            'format![r"REPLACE INTO `{table}` VALUES (?1)"]',
        )
        for source in samples:
            with self.subTest(source=source):
                self.assertEqual(len(CHECK.findings(PATH, source)), 1)


if __name__ == "__main__":
    unittest.main()
