//! Reserved group chat tables and their typed local API.

mod api;
mod commit;
mod model;
pub use commit::{
    GROUP_EVENT_CREATED, GROUP_EVENT_MEMBER_ADDED, GROUP_EVENT_MEMBER_BANNED,
    GROUP_EVENT_MEMBER_REMOVED,
};
pub use model::{
    Group, GroupCursor, GroupEvent, GroupFlag, GroupLink, GroupMember, GroupMention, LocalValue,
    MemberCard,
};

pub use dyapp_messaging::mls::{
    GroupMemberMetadata, GroupMetadata, GroupRole, GroupSource, GroupState, GROUP_PERMISSIONS_MASK,
    MAX_GROUP_MEMBERS, PERMISSION_ADD_MEMBERS, PERMISSION_BAN, PERMISSION_CHANGE_ROLES,
    PERMISSION_EDIT_INFO, PERMISSION_MANAGE_LINKS, PERMISSION_PIN, PERMISSION_REMOVE_MEMBERS,
};

pub(super) const SCHEMA: &str = r"
CREATE TABLE `chat_groups` (
    `group_id` BLOB PRIMARY KEY NOT NULL CHECK (length(`group_id`) > 0),
    -- own membership: 1 invited, 2 member, 3 left, 4 removed, 5 awaiting approval, 6 banned
    `state` INTEGER NOT NULL CHECK (`state` IN (1, 2, 3, 4, 5, 6)),
    `epoch` INTEGER NOT NULL CHECK (`epoch` >= 0),
    `name` TEXT NOT NULL DEFAULT '' CHECK (length(CAST(`name` AS BLOB)) <= 64),
    `description` TEXT NOT NULL DEFAULT '' CHECK (length(CAST(`description` AS BLOB)) <= 1024),
    -- attachment descriptor, as in chat_attachments
    `avatar` BLOB CHECK (`avatar` IS NULL OR length(`avatar`) BETWEEN 1 AND 2048),
    `pinned_author` TEXT,
    `pinned_message` BLOB CHECK (`pinned_message` IS NULL OR length(`pinned_message`) = 16),
    -- permission bit mask; code rejects a change with an unknown bit
    `permissions` INTEGER NOT NULL DEFAULT 0 CHECK (`permissions` BETWEEN 0 AND 4294967295),
    `muted` INTEGER NOT NULL DEFAULT 0 CHECK (`muted` IN (0, 1)),
    `muted_hlc` INTEGER NOT NULL DEFAULT 0,
    `muted_device` BLOB NOT NULL DEFAULT x'',
    `favorite` INTEGER NOT NULL DEFAULT 0 CHECK (`favorite` IN (0, 1)),
    `favorite_hlc` INTEGER NOT NULL DEFAULT 0,
    `favorite_device` BLOB NOT NULL DEFAULT x'',
    CHECK ((`pinned_author` IS NULL) = (`pinned_message` IS NULL))
) STRICT;

CREATE TABLE `chat_group_members` (
    `group_id` BLOB NOT NULL CHECK (length(`group_id`) > 0),
    `peer_id` TEXT NOT NULL CHECK (length(`peer_id`) > 0),
    -- 1 owner, 2 admin, 3 member
    `role` INTEGER NOT NULL CHECK (`role` IN (1, 2, 3)),
    -- same codes as chat_groups.state
    `state` INTEGER NOT NULL CHECK (`state` IN (1, 2, 3, 4, 5, 6)),
    -- 1 added by a member, 2 joined through a link
    `source` INTEGER NOT NULL CHECK (`source` IN (1, 2)),
    `added_by` TEXT,
    -- the link used to join; link uses are counted from this column
    `via_link` BLOB CHECK (`via_link` IS NULL OR (length(`via_link`) = 16 AND `source` = 2)),
    `since_epoch` INTEGER NOT NULL CHECK (`since_epoch` >= 0),
    -- member card; NULL until the member publishes one
    `display_name` TEXT CHECK (`display_name` IS NULL OR length(CAST(`display_name` AS BLOB)) <= 64),
    `photo` BLOB CHECK (`photo` IS NULL OR length(`photo`) BETWEEN 1 AND 2048),
    `card_hlc` INTEGER NOT NULL DEFAULT 0,
    `card_device` BLOB NOT NULL DEFAULT x'',
    `card_operation` BLOB CHECK (`card_operation` IS NULL OR length(`card_operation`) = 16),
    PRIMARY KEY (`group_id`, `peer_id`)
) STRICT;

-- at most one current owner
CREATE UNIQUE INDEX `chat_group_owner` ON `chat_group_members` (`group_id`)
    WHERE `role` = 1 AND `state` = 2;

-- blocking, shared groups and profile removal look members up by peer
CREATE INDEX `chat_group_members_peer` ON `chat_group_members` (`peer_id`);

-- invite links; the secret is sealed and there is no use counter (see via_link)
CREATE TABLE `chat_group_links` (
    `group_id` BLOB NOT NULL CHECK (length(`group_id`) > 0),
    `link_id` BLOB NOT NULL CHECK (length(`link_id`) = 16),
    `sealed_secret` BLOB NOT NULL CHECK (length(`sealed_secret`) BETWEEN 1 AND 256),
    `created_by` TEXT NOT NULL CHECK (length(`created_by`) > 0),
    `created_epoch` INTEGER NOT NULL CHECK (`created_epoch` >= 0),
    `revoked_epoch` INTEGER CHECK (`revoked_epoch` IS NULL OR `revoked_epoch` >= `created_epoch`),
    `expires_at_ms` INTEGER CHECK (`expires_at_ms` IS NULL OR `expires_at_ms` > 0),
    `max_uses` INTEGER CHECK (`max_uses` IS NULL OR `max_uses` >= 1),
    -- 1: a member joining through the link waits for admin approval (state 5)
    `approval` INTEGER NOT NULL DEFAULT 0 CHECK (`approval` IN (0, 1)),
    PRIMARY KEY (`group_id`, `link_id`)
) STRICT;

-- read cursor of the epoch topic on each node
CREATE TABLE `chat_group_cursors` (
    `group_id` BLOB NOT NULL CHECK (length(`group_id`) > 0),
    `topic` BLOB NOT NULL CHECK (length(`topic`) = 32),
    `node` TEXT NOT NULL CHECK (length(`node`) > 0),
    `epoch` INTEGER NOT NULL CHECK (`epoch` >= 0),
    `seq` INTEGER NOT NULL CHECK (`seq` >= 0),
    PRIMARY KEY (`group_id`, `topic`, `node`)
) STRICT;

-- messages that mention or answer the owner; keyed like chat_messages so the flag needs no
-- new column in the message table
CREATE TABLE `chat_group_mentions` (
    `group_id` BLOB NOT NULL CHECK (length(`group_id`) > 0),
    `author` TEXT NOT NULL CHECK (length(`author`) > 0),
    `message_id` BLOB NOT NULL CHECK (length(`message_id`) = 16),
    `unread` INTEGER NOT NULL DEFAULT 1 CHECK (`unread` IN (0, 1)),
    PRIMARY KEY (`group_id`, `author`, `message_id`)
) STRICT;

-- pending requests survive restart and are consumed by the membership Commit
CREATE TABLE `chat_group_pending_join_requests` (
    `group_id` BLOB NOT NULL CHECK (length(`group_id`) = 16),
    `requester` TEXT NOT NULL CHECK (length(`requester`) = 64),
    `request_id` BLOB NOT NULL CHECK (length(`request_id`) = 16),
    `request` BLOB NOT NULL CHECK (length(`request`) <= 1024),
    PRIMARY KEY (`group_id`, `requester`, `request_id`)
) STRICT;

-- accepted join requests are deduplicated atomically with their membership Commit
CREATE TABLE `chat_group_join_requests` (
    `group_id` BLOB NOT NULL CHECK (length(`group_id`) > 0),
    `requester` TEXT NOT NULL CHECK (length(`requester`) > 0),
    `request_id` BLOB NOT NULL CHECK (length(`request_id`) = 16),
    PRIMARY KEY (`group_id`, `requester`, `request_id`)
) STRICT;

-- system feed lines such as a member added
CREATE TABLE `chat_group_events` (
    `event_order` INTEGER PRIMARY KEY AUTOINCREMENT,
    `group_id` BLOB NOT NULL CHECK (length(`group_id`) > 0),
    `epoch` INTEGER NOT NULL CHECK (`epoch` >= 0),
    -- event kind; code owns the list, the range leaves room for new kinds without a migration
    `kind` INTEGER NOT NULL CHECK (`kind` BETWEEN 1 AND 255),
    `actor` TEXT NOT NULL CHECK (length(`actor`) > 0),
    `target` TEXT CHECK (`target` IS NULL OR length(`target`) > 0),
    -- arrival_order of the group's last message when applied; 0 if there are no messages
    `after_arrival` INTEGER NOT NULL CHECK (`after_arrival` >= 0),
    `at_ms` INTEGER NOT NULL CHECK (`at_ms` > 0),
    -- new value (name, role and so on) when the event needs one
    `detail` BLOB CHECK (`detail` IS NULL OR length(`detail`) BETWEEN 1 AND 1024)
) STRICT;

CREATE INDEX `chat_group_events_feed` ON `chat_group_events` (`group_id`, `after_arrival`);

-- MLS state of each group kept apart: a 1000-member tree takes about 0.5 MB and must not be
-- rewritten with the shared mls_state on every message
CREATE TABLE `mls_group_state` (
    `group_id` BLOB PRIMARY KEY NOT NULL CHECK (length(`group_id`) > 0),
    `sealed` BLOB NOT NULL,
    `revision` INTEGER NOT NULL CHECK (`revision` >= 0)
) STRICT;
";

#[cfg(test)]
#[path = "groups/api_tests.rs"]
mod api_tests;
#[cfg(test)]
mod tests {
    use crate::store::Store;
    use dyapp_identity::Identity;

    const LINK: &str = "x'000102030405060708090a0b0c0d0e0f'";

    #[test]
    fn reserved_group_tables_accept_realistic_rows_and_reject_bad_ones() {
        let dir = dyapp_test_support::test_dir().unwrap();
        let owner = Identity::from_secret(&[7; 32]);
        let store = Store::open(&dir.path().join("client.db"), &owner).unwrap();
        let run = |sql: &str| store.db.execute_batch(sql);
        for sql in [
            "INSERT INTO `chat_groups` (`group_id`, `state`, `epoch`) VALUES (x'01', 2, 0)".to_owned(),
            "INSERT INTO `chat_group_members` (`group_id`, `peer_id`, `role`, `state`, `source`, `since_epoch`) \
             VALUES (x'01', 'alice', 1, 2, 1, 0)".to_owned(),
            // sql-format: LINK is the test-only literal constant above.
            format!(
                "INSERT INTO `chat_group_members` (`group_id`, `peer_id`, `role`, `state`, `source`, `via_link`, `since_epoch`) \
                 VALUES (x'01', 'bob', 3, 5, 2, {LINK}, 1)"
            ),
            // sql-format: LINK is the test-only literal constant above.
            format!(
                "INSERT INTO `chat_group_links` (`group_id`, `link_id`, `sealed_secret`, `created_by`, `created_epoch`) \
                 VALUES (x'01', {LINK}, x'aa', 'alice', 0)"
            ),
            "INSERT INTO `chat_group_cursors` VALUES (x'01', zeroblob(32), 'node', 0, 0)".to_owned(),
            "INSERT INTO `chat_group_mentions` VALUES (x'01', 'bob', zeroblob(16), 1)".to_owned(),
            "INSERT INTO `chat_group_events` (`group_id`, `epoch`, `kind`, `actor`, `target`, `after_arrival`, `at_ms`) \
             VALUES (x'01', 1, 2, 'alice', 'bob', 0, 1)".to_owned(),
            "INSERT INTO `mls_group_state` VALUES (x'01', x'aa', 0)".to_owned(),
        ] {
            run(&sql).unwrap_or_else(|error| panic!("{sql}: {error}"));
        }
        for sql in [
            "INSERT INTO `chat_group_members` (`group_id`, `peer_id`, `role`, `state`, `source`, `since_epoch`) \
             VALUES (x'01', 'carol', 4, 2, 1, 0)".to_owned(),
            "INSERT INTO `chat_group_members` (`group_id`, `peer_id`, `role`, `state`, `source`, `since_epoch`) \
             VALUES (x'01', 'carol', 3, 7, 1, 0)".to_owned(),
            "UPDATE `chat_groups` SET `name` = substr(hex(zeroblob(33)), 1, 65)".to_owned(),
            "UPDATE `chat_groups` SET `pinned_author` = 'alice'".to_owned(),
            "INSERT INTO `chat_group_members` (`group_id`, `peer_id`, `role`, `state`, `source`, `since_epoch`) \
             VALUES (x'01', 'carol', 1, 2, 1, 0)".to_owned(),
            "INSERT INTO `chat_group_cursors` VALUES (x'01', zeroblob(31), 'node', 0, 0)".to_owned(),
            "INSERT INTO `chat_group_cursors` VALUES (x'01', zeroblob(32), 'other', 0, -1)".to_owned(),
            "INSERT INTO `chat_group_links` (`group_id`, `link_id`, `sealed_secret`, `created_by`, `created_epoch`) \
             VALUES (x'01', zeroblob(15), x'aa', 'alice', 0)".to_owned(),
            // sql-format: LINK is the test-only literal constant above.
            format!(
                "INSERT INTO `chat_group_members` (`group_id`, `peer_id`, `role`, `state`, `source`, `via_link`, `since_epoch`) \
                 VALUES (x'01', 'dan', 3, 2, 1, {LINK}, 1)"
            ),
            "INSERT INTO `chat_group_events` (`group_id`, `epoch`, `kind`, `actor`, `after_arrival`, `at_ms`) \
             VALUES (x'01', 1, 0, 'alice', 0, 1)".to_owned(),
            "INSERT INTO `chat_group_mentions` VALUES (x'01', 'bob', zeroblob(15), 1)".to_owned(),
        ] {
            assert!(run(&sql).is_err(), "{sql}");
        }
    }
}
