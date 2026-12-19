-- Exported from the original v0.0.1 compatibility fixture.
PRAGMA user_version = 0;
PRAGMA application_id = 0;
BEGIN TRANSACTION;
CREATE TABLE `deny` (
                     `entry` TEXT PRIMARY KEY,
                     `note` TEXT NOT NULL,
                     `added` INTEGER NOT NULL
                 );
INSERT INTO "deny" VALUES('203.0.113.0/24','migration-fixture',1797377801);
CREATE TABLE `received` (
                     `peer` TEXT PRIMARY KEY,
                     `time` INTEGER NOT NULL,
                     `record` BLOB NOT NULL,
                     `received` INTEGER NOT NULL
                 );
COMMIT;
