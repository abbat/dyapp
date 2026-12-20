-- Exported from the original v0.0.1 compatibility fixture.
PRAGMA user_version = 0;
PRAGMA application_id = 0;
BEGIN TRANSACTION;
CREATE TABLE `envelopes` (
         `seq` INTEGER PRIMARY KEY,
         `mailbox` BLOB NOT NULL,
         `id` BLOB NOT NULL,
         `record` BLOB NOT NULL,
         `size` INTEGER NOT NULL,
         `expires_at` INTEGER NOT NULL,
         `class` INTEGER NOT NULL DEFAULT 0,
         `token_key` BLOB,
         `via` BLOB NOT NULL DEFAULT x'',
         `source_group` BLOB NOT NULL DEFAULT x'',
         UNIQUE (`mailbox`, `id`)
     );
INSERT INTO "envelopes" VALUES(1,X'0808080808080808080808080808080808080808080808080808080808080808',X'CE7E787D506CBA6D74DC1D141D60D1AE',X'0A204035754E238AA19EF9989A8DEDF0BA5580FC6B1191F0F7B621075AC80B237B6A12500A10CE7E787D506CBA6D74DC1D141D60D1AE122008080808080808080808080808080808080808080808080808080808080808081A1A72656C65617365206D6967726174696F6E20656E76656C6F70651A40492A3AAFF8CFEE281AFC446065C7B1D16F7D88FF69C5792B22AD75C9F8905B15AA952648777F3A8F7786ECF817D39B7431537FE0C0C891AE87FC0810B496EF06',182,1797464890,0,NULL,X'817B632F89EF66D4',X'2F5CF23501BBECED');
CREATE TABLE `revoked` (`mailbox` BLOB NOT NULL, `token_key` BLOB NOT NULL,
             `expires_at` INTEGER NOT NULL, PRIMARY KEY (`mailbox`, `token_key`)) WITHOUT ROWID;
CREATE TABLE `revokes` (`seq` INTEGER PRIMARY KEY,
             `mailbox` BLOB NOT NULL, `record` BLOB NOT NULL, `expires_at` INTEGER NOT NULL,
             UNIQUE (`mailbox`, `record`));
CREATE TABLE `tokenless_mailbox` (`mailbox` BLOB NOT NULL,
             `class` INTEGER NOT NULL, `bytes` INTEGER NOT NULL, PRIMARY KEY (`mailbox`, `class`))
             WITHOUT ROWID;
INSERT INTO "tokenless_mailbox" VALUES(X'0808080808080808080808080808080808080808080808080808080808080808',0,182);
CREATE TABLE `tokenless_total` (`class` INTEGER PRIMARY KEY,
             `bytes` INTEGER NOT NULL);
INSERT INTO "tokenless_total" VALUES(0,182);
CREATE INDEX `envelopes_expiry` ON `envelopes` (`expires_at`);
CREATE INDEX `envelopes_class` ON `envelopes` (`mailbox`, `class`, `seq`, `size`);
CREATE INDEX `envelopes_tokenless` ON `envelopes`
             (`mailbox`, `class`, `via`, `source_group`, `seq`, `size`) WHERE `token_key` IS NULL;
CREATE INDEX `envelopes_tokened` ON `envelopes`
             (`mailbox`, `token_key`, `class`, `seq`, `size`) WHERE `token_key` IS NOT NULL;
CREATE INDEX `tokenless_mailbox_bytes` ON `tokenless_mailbox` (`class`, `bytes`);
CREATE TRIGGER `tokenless_insert` AFTER INSERT ON `envelopes`
             WHEN NEW.`token_key` IS NULL BEGIN
             INSERT INTO `tokenless_mailbox` VALUES (NEW.`mailbox`, NEW.`class`, NEW.`size`)
                 ON CONFLICT (`mailbox`, `class`) DO UPDATE SET `bytes` = `bytes` + excluded.`bytes`;
             INSERT INTO `tokenless_total` VALUES (NEW.`class`, NEW.`size`)
                 ON CONFLICT (`class`) DO UPDATE SET `bytes` = `bytes` + excluded.`bytes`;
         END;
CREATE TRIGGER `tokenless_delete` AFTER DELETE ON `envelopes`
             WHEN OLD.`token_key` IS NULL BEGIN
             UPDATE `tokenless_mailbox` SET `bytes` = `bytes` - OLD.`size`
                 WHERE `mailbox` = OLD.`mailbox` AND `class` = OLD.`class`;
             DELETE FROM `tokenless_mailbox`
                 WHERE `mailbox` = OLD.`mailbox` AND `class` = OLD.`class` AND `bytes` <= 0;
             UPDATE `tokenless_total` SET `bytes` = `bytes` - OLD.`size` WHERE `class` = OLD.`class`;
         END;
CREATE INDEX `revoked_expiry` ON `revoked` (`expires_at`);
CREATE INDEX `revokes_expiry` ON `revokes` (`expires_at`);
COMMIT;
