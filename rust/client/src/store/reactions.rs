//! Reserved storage for message reactions and recently used emoji.

pub(super) const SCHEMA: &str = r"
CREATE TABLE `chat_reactions` (
    `group_id` BLOB NOT NULL CHECK (length(`group_id`) > 0),
    `author` TEXT NOT NULL CHECK (length(`author`) > 0),
    `message_id` BLOB NOT NULL CHECK (length(`message_id`) = 16),
    `reactor` TEXT NOT NULL CHECK (length(`reactor`) > 0),
    `emoji` TEXT NOT NULL CHECK (length(CAST(`emoji` AS BLOB)) BETWEEN 1 AND 64),
    `hlc` INTEGER NOT NULL CHECK (`hlc` >= 0),
    `device` BLOB NOT NULL CHECK (length(`device`) = 32),
    `operation_id` BLOB NOT NULL CHECK (length(`operation_id`) = 16),
    `removed` INTEGER NOT NULL CHECK (`removed` IN (0, 1)),
    `unread` INTEGER NOT NULL DEFAULT 0 CHECK (`unread` IN (0, 1)),
    `delivery_generation` BLOB CHECK (`delivery_generation` IS NULL OR length(`delivery_generation`) = 16),
    `delivery_state` INTEGER CHECK (`delivery_state` IS NULL OR `delivery_state` IN (0, 1, 2)),
    CHECK ((`delivery_generation` IS NULL) = (`delivery_state` IS NULL)),
    PRIMARY KEY (`group_id`, `author`, `message_id`, `reactor`, `emoji`)
) STRICT;
CREATE TABLE `reaction_recents` (
    `emoji` TEXT PRIMARY KEY CHECK (length(CAST(`emoji` AS BLOB)) BETWEEN 1 AND 64),
    `used_hlc` INTEGER NOT NULL CHECK (`used_hlc` >= 0)
) STRICT;
CREATE TRIGGER `chat_reactions_target_insert` BEFORE INSERT ON `chat_reactions`
WHEN NOT EXISTS (SELECT 1 FROM `chat_messages` WHERE `group_id` = `NEW`.`group_id` AND `author` = `NEW`.`author` AND `message_id` = `NEW`.`message_id` AND `deleted` = 0)
     AND NOT EXISTS (SELECT 1 FROM `chat_attachments` WHERE `group_id` = `NEW`.`group_id` AND `author` = `NEW`.`author` AND `message_id` = `NEW`.`message_id`)
BEGIN
    SELECT RAISE(ABORT, 'missing reaction target');
END;
CREATE TRIGGER `chat_reactions_target_update` BEFORE UPDATE OF `group_id`, `author`, `message_id` ON `chat_reactions`
WHEN NOT EXISTS (SELECT 1 FROM `chat_messages` WHERE `group_id` = `NEW`.`group_id` AND `author` = `NEW`.`author` AND `message_id` = `NEW`.`message_id` AND `deleted` = 0)
     AND NOT EXISTS (SELECT 1 FROM `chat_attachments` WHERE `group_id` = `NEW`.`group_id` AND `author` = `NEW`.`author` AND `message_id` = `NEW`.`message_id`)
BEGIN
    SELECT RAISE(ABORT, 'missing reaction target');
END;
CREATE TRIGGER `chat_reactions_cleared` AFTER INSERT ON `chat_cleared`
BEGIN
    DELETE FROM `chat_reactions` WHERE `group_id` = `NEW`.`group_id` AND `author` = `NEW`.`author` AND `message_id` = `NEW`.`message_id`;
END;
CREATE TRIGGER `chat_reactions_text_deleted` AFTER UPDATE OF `deleted` ON `chat_messages` WHEN `NEW`.`deleted` = 1
BEGIN
    DELETE FROM `chat_reactions` WHERE `group_id` = `NEW`.`group_id` AND `author` = `NEW`.`author` AND `message_id` = `NEW`.`message_id`;
END;
CREATE TRIGGER `chat_reactions_media_deleted` AFTER DELETE ON `chat_attachments`
BEGIN
    DELETE FROM `chat_reactions` WHERE `group_id` = `OLD`.`group_id` AND `author` = `OLD`.`author` AND `message_id` = `OLD`.`message_id`;
END;
CREATE TRIGGER `chat_reactions_text_removed` AFTER DELETE ON `chat_messages`
BEGIN
    DELETE FROM `chat_reactions` WHERE `group_id` = `OLD`.`group_id` AND `author` = `OLD`.`author` AND `message_id` = `OLD`.`message_id`;
END;
";

#[cfg(test)]
mod tests {
    use crate::store::Store;
    use dyapp_identity::Identity;

    #[test]
    fn reserved_reactions_validate_targets_and_emoji_bytes() {
        let dir = dyapp_test_support::test_dir().unwrap();
        let owner = Identity::from_secret(&[7; 32]);
        let store = Store::open(&dir.path().join("client.db"), &owner).unwrap();
        let db = &store.db;
        db.execute_batch(
            "INSERT INTO `chat_messages`
                 (`group_id`, `author`, `message_id`, `text`, `original_digest`, `edited`, `deleted`)
             VALUES (x'01', 'alice', zeroblob(16), x'01', zeroblob(32), 0, 0)",
        )
        .unwrap();
        let react = |group: &[u8], emoji: &str| {
            db.execute(
                "INSERT INTO `chat_reactions`
                     (`group_id`, `author`, `message_id`, `reactor`, `emoji`, `hlc`, `device`,
                      `operation_id`, `removed`)
                 VALUES (?1, 'alice', zeroblob(16), 'bob', ?2, 1, zeroblob(32), zeroblob(16), 0)",
                rusqlite::params![group, emoji],
            )
        };
        react(&[1], "👍").unwrap();
        react(&[1], &"❤".repeat(12)).unwrap();
        assert!(react(&[1], &"❤".repeat(22)).is_err());
        assert!(react(&[2], "👍").is_err());
        assert_eq!(
            db.execute(
                "UPDATE `chat_reactions` SET `removed` = 1 WHERE `emoji` = ?1",
                ["👍"],
            )
            .unwrap(),
            1
        );
        let count = |sql| db.query_row(sql, [], |row| row.get::<_, i64>(0)).unwrap();
        assert_eq!(count("SELECT count(*) FROM `chat_reactions`"), 2);
        db.execute_batch("UPDATE `chat_messages` SET `deleted` = 1, `text` = NULL")
            .unwrap();
        assert_eq!(count("SELECT count(*) FROM `chat_reactions`"), 0);
    }
}
