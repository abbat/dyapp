-- Exported from the original v0.0.1 compatibility fixture.
PRAGMA user_version = 0;
PRAGMA application_id = 0;
BEGIN TRANSACTION;
CREATE TABLE `buckets` (
         `namespace` TEXT NOT NULL,
         `key` BLOB NOT NULL,
         `available` INTEGER NOT NULL,
         `refill_at` INTEGER NOT NULL,
         `expires_at` INTEGER NOT NULL,
         PRIMARY KEY (`namespace`, `key`)
     ) WITHOUT ROWID;
CREATE TABLE `meta` (
         `name` TEXT PRIMARY KEY,
         `value` BLOB NOT NULL
     ) WITHOUT ROWID;
INSERT INTO "meta" VALUES('bucket_hash',X'BEC40F1988532BB3BDBEC4C6F8635631597746B2DD6D3D1917BE67EA59A0869F');
CREATE TABLE `reputation` (
         `namespace` TEXT NOT NULL,
         `key` BLOB NOT NULL,
         `strikes` INTEGER NOT NULL,
         `last_at` INTEGER NOT NULL,
         `expires_at` INTEGER NOT NULL,
         PRIMARY KEY (`namespace`, `key`)
     ) WITHOUT ROWID;
CREATE TABLE `traffic` (
         `namespace` TEXT PRIMARY KEY,
         `second` INTEGER NOT NULL,
         `bytes` INTEGER NOT NULL
     ) WITHOUT ROWID;
CREATE INDEX `buckets_expiry` ON `buckets` (`expires_at`);
CREATE INDEX `reputation_expiry` ON `reputation` (`expires_at`);
COMMIT;
