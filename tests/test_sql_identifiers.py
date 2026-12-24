"""SQLite identifiers use backticks; grammar tokens and values stay bare."""

import importlib.util
import unittest
from pathlib import Path

ROOT = Path(__file__).parents[1]
SCRIPT = ROOT / "tests/scripts/check-sql-identifiers.py"
SPEC = importlib.util.spec_from_file_location("sql_identifiers", SCRIPT)
assert SPEC is not None and SPEC.loader is not None
CHECK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECK)
PATH = ROOT / "rust/client/src/example.rs"


class SqlIdentifiers(unittest.TestCase):
    def test_unquoted_table_column_index_and_alias_fail(self) -> None:
        source = """let query = "SELECT record FROM profiles AS p
    WHERE p.peer_id = ?";
let index = "CREATE INDEX profiles_peer ON profiles (peer_id)";"""
        errors = CHECK.findings(PATH, source)
        for identifier in (
            "record",
            "profiles",
            "p",
            "peer_id",
            "profiles_peer",
        ):
            self.assertTrue(
                any(f"`{identifier}`" in error for error in errors), identifier
            )

    def test_quoted_identifiers_and_grammar_pass(self) -> None:
        source = """let query = "SELECT `record`, COUNT(*) AS `count`
    FROM `profiles` AS `p`
    WHERE `p`.`peer_id` = ?1 ORDER BY `record` COLLATE NOCASE";
let schema = "CREATE TABLE IF NOT EXISTS `profiles` (
    `id` INTEGER PRIMARY KEY,
    `record` TEXT NOT NULL DEFAULT 'record'
) WITHOUT ROWID";
let pragma = "PRAGMA table_info(`profiles`)";
let migration = "CREATE TABLE `profiles` (`id` BLOB DEFAULT x'');
    PRAGMA user_version = 1";
let function = "SELECT COALESCE(`profiles`.`record`, 'record')
    FROM `profiles`";
let comment = "SELECT `record` FROM `profiles`
    -- unquoted comment
    /* another unquoted comment */ WHERE `record` <> 'unquoted value'";"""
        self.assertEqual(CHECK.findings(PATH, source), [])

    def test_dynamic_quoted_identifiers_and_non_sql_pass(self) -> None:
        source = """let query = format!(
    "DELETE FROM `{table}` WHERE `id` = ?"
);
let clause = format!("SELECT `record` FROM `profiles`
    {after_clause}");
let message = "an unquoted word in prose, not a SQL literal";
let error = "update feed too large";
let value = "unrelated";"""
        self.assertEqual(CHECK.findings(PATH, source), [])


if __name__ == "__main__":
    unittest.main()
