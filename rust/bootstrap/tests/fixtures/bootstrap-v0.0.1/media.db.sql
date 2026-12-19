-- Exported from the original v0.0.1 compatibility fixture.
PRAGMA user_version = 0;
PRAGMA application_id = 0;
BEGIN TRANSACTION;
CREATE TABLE `attachments` (
    `slot` TEXT PRIMARY KEY, `release` BLOB NOT NULL, `owner` TEXT NOT NULL,
    `expires` INTEGER NOT NULL, `created` INTEGER NOT NULL, `record` BLOB
);
CREATE TABLE `blobs` (
    `owner` TEXT NOT NULL, `hash` BLOB NOT NULL, `size` INTEGER, `cost` INTEGER,
    PRIMARY KEY (`owner`, `hash`)
);
INSERT INTO "blobs" VALUES('b600306cfa76723fdec395e53a9b3d9fdb78b1e2d7a23c32fcbcd2dc6d0c4092',X'C96395219DE7D276B0517C7B090A8D320E8CE8F2B839479CF509E58CBFE7CF22',31,155);
CREATE TABLE `cache` (`hash` BLOB PRIMARY KEY, `size` INTEGER NOT NULL,
    `read` INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE `keep_history` (
    `owner` TEXT NOT NULL, `version` INTEGER NOT NULL CHECK (`version` > 0), `record` BLOB NOT NULL,
    PRIMARY KEY (`owner`, `version`)
) WITHOUT ROWID;
CREATE TABLE `keep_pending` (
    `owner` TEXT PRIMARY KEY, `target` BLOB NOT NULL, `version` INTEGER NOT NULL,
    `time` INTEGER NOT NULL, `frontier` BLOB NOT NULL,
    `bytes` INTEGER NOT NULL CHECK (`bytes` >= 0)
);
CREATE TABLE `keep_pending_records` (
    `owner` TEXT NOT NULL, `version` INTEGER NOT NULL, `record` BLOB NOT NULL,
    PRIMARY KEY (`owner`, `version`)
) WITHOUT ROWID;
CREATE TABLE `manifests` (`hash` BLOB PRIMARY KEY, `record` BLOB NOT NULL);
CREATE TABLE `owners` (
    `owner` TEXT PRIMARY KEY, `version` INTEGER NOT NULL, `last_seen` INTEGER NOT NULL, `record` BLOB,
    `history_bytes` INTEGER NOT NULL DEFAULT 0 CHECK (`history_bytes` >= 0)
);
INSERT INTO "owners" VALUES('b600306cfa76723fdec395e53a9b3d9fdb78b1e2d7a23c32fcbcd2dc6d0c4092',1,1797360000,X'0A20197F6B23E16C8532C6ABC838FACD5EA789BE0C76B2920334039BFA8B3D368D61122A08011220C96395219DE7D276B0517C7B090A8D320E8CE8F2B839479CF509E58CBFE7CF2218809386D9061A40C5F9D8084F810EA413FDD9008243C862CB1A224D56B8DEBF63545F5F3DEE726DD6F3C9D292B51F9E6F7D9467CFE055BEFBBF8BFD6B644E8A707BFE94AAAE610A',0);
CREATE TABLE `purges` (`id` INTEGER PRIMARY KEY CHECK (`id` = 1), `count` INTEGER NOT NULL);
INSERT INTO "purges" VALUES(1,0);
CREATE TABLE `released` (`release` BLOB PRIMARY KEY, `expires` INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE `shards` (`hash` BLOB NOT NULL, `idx` INTEGER NOT NULL,
    `data` BLOB NOT NULL, PRIMARY KEY (`hash`, `idx`));
CREATE INDEX `owners_seen` ON `owners` (`last_seen`);
CREATE INDEX `blobs_hash` ON `blobs` (`hash`);
CREATE INDEX `attachments_owner` ON `attachments` (`owner`);
CREATE INDEX `attachments_release` ON `attachments` (`release`);
CREATE INDEX `attachments_created` ON `attachments` (`created`);
CREATE INDEX `released_expires` ON `released` (`expires`);
CREATE INDEX `cache_read` ON `cache` (`read`);
CREATE INDEX `keep_pending_time` ON `keep_pending` (`time`);
COMMIT;
