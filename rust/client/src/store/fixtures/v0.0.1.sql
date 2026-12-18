-- Schema extracted from v0.0.1 (83d44867833230c0527f881af9ca0595f7a954e0).
-- Blocks are in the order used by create_schema in the released client.
CREATE TABLE `profile_binding` (
    `slot` INTEGER PRIMARY KEY CHECK (`slot` = 1),
    `peer_id` TEXT NOT NULL
) STRICT;
CREATE TABLE `mls_state` (
    `slot` INTEGER PRIMARY KEY CHECK (`slot` = 1),
    `sealed` BLOB NOT NULL,
    `revision` INTEGER NOT NULL CHECK (`revision` >= 0)
) STRICT;
CREATE TABLE `inbox` (
    `mailbox` BLOB NOT NULL CHECK (length(`mailbox`) = 32),
    `envelope_id` BLOB NOT NULL CHECK (length(`envelope_id`) = 16),
    `kind` INTEGER NOT NULL,
    `payload` BLOB,
    `ack_pending` INTEGER NOT NULL CHECK (`ack_pending` IN (0, 1)), `received_at_ms` INTEGER NOT NULL CHECK (`received_at_ms` >= 0),
    PRIMARY KEY (`mailbox`, `envelope_id`)
) STRICT;
CREATE TABLE `outbox` (
    `mailbox` BLOB NOT NULL CHECK (length(`mailbox`) = 32),
    `envelope_id` BLOB NOT NULL CHECK (length(`envelope_id`) = 16),
    `signed_envelope` BLOB NOT NULL,
    `retry_at_ms` INTEGER NOT NULL,
    `attempts` INTEGER NOT NULL CHECK (`attempts` >= 0),
    -- Rows staged before receipts keep waiting for one; NULL until a node takes the write.
    `awaits_receipt` INTEGER NOT NULL DEFAULT 1 CHECK (`awaits_receipt` IN (0, 1)),
    `accepted_at_ms` INTEGER,
    -- The latest node to accept the write and when; NULL once the node is faulted for it.
    `accepted_by` TEXT,
    `last_accepted_ms` INTEGER,
    `expires_at_ms` INTEGER,
    -- The MLS group and logical target/generation of a chat text, edit or delete.
    `chat_group` BLOB,
    `chat_message_id` BLOB CHECK (`chat_message_id` IS NULL OR length(`chat_message_id`) = 16),
    `chat_generation_id` BLOB CHECK (`chat_generation_id` IS NULL OR length(`chat_generation_id`) = 16),
    CHECK ((`chat_message_id` IS NULL) = (`chat_generation_id` IS NULL)),
    PRIMARY KEY (`mailbox`, `envelope_id`)
) STRICT;
CREATE TABLE `settings` (
    `key` TEXT PRIMARY KEY,
    `format_version` INTEGER NOT NULL CHECK (`format_version` > 0),
    `value` BLOB NOT NULL
) STRICT;
CREATE TABLE `pass_history` (
    `peer_id` TEXT PRIMARY KEY,
    `passed` INTEGER NOT NULL CHECK (`passed` IN (0, 1)),
    `updated_hlc` INTEGER NOT NULL,
    `updated_device` BLOB NOT NULL DEFAULT x''
) STRICT;
CREATE TABLE `conversation_groups` (
    `group_id` BLOB PRIMARY KEY CHECK (length(`group_id`) > 0),
    `peer_id` TEXT NOT NULL CHECK (length(`peer_id`) > 0)
) STRICT;
CREATE TABLE `interaction_ledger` (
    `sender` TEXT NOT NULL CHECK (length(`sender`) > 0),
    `event_id` BLOB NOT NULL CHECK (length(`event_id`) = 16),
    `target` TEXT NOT NULL CHECK (length(`target`) > 0),
    `device` BLOB NOT NULL CHECK (length(`device`) > 0),
    `payload` BLOB NOT NULL CHECK (length(`payload`) = 26),
    PRIMARY KEY (`sender`, `event_id`)
) STRICT;
CREATE TABLE `like_state` (
    `sender` TEXT NOT NULL,
    `target` TEXT NOT NULL,
    `liked` INTEGER NOT NULL CHECK (`liked` IN (0, 1)),
    `hlc` INTEGER NOT NULL CHECK (`hlc` >= 0),
    `device` BLOB NOT NULL,
    `event_id` BLOB NOT NULL CHECK (length(`event_id`) = 16),
    PRIMARY KEY (`sender`, `target`)
) STRICT;
CREATE TABLE `view_days` (
    `sender` TEXT NOT NULL,
    `target` TEXT NOT NULL,
    `day` INTEGER NOT NULL CHECK (`day` >= 0),
    PRIMARY KEY (`sender`, `target`, `day`)
) STRICT;
CREATE TABLE `held_tokens` (
    `mailbox` BLOB NOT NULL CHECK (length(`mailbox`) = 32),
    `epoch` INTEGER NOT NULL CHECK (`epoch` >= 0),
    `sealed_key` BLOB NOT NULL,
    `token` BLOB,
    PRIMARY KEY (`mailbox`, `epoch`)
) STRICT;
CREATE TABLE `issued_tokens` (
    `mailbox` BLOB NOT NULL CHECK (length(`mailbox`) = 32),
    `token_key` BLOB NOT NULL CHECK (length(`token_key`) = 32),
    `epoch` INTEGER NOT NULL CHECK (`epoch` >= 0),
    `contact` TEXT NOT NULL CHECK (length(`contact`) > 0),
    `revoked` INTEGER NOT NULL DEFAULT 0 CHECK (`revoked` IN (0, 1)),
    PRIMARY KEY (`mailbox`, `token_key`, `epoch`)
) STRICT;
CREATE INDEX `issued_tokens_contact` ON `issued_tokens` (`contact`);
PRAGMA user_version = 1;
CREATE TABLE `conversations` (
    `peer_id` TEXT PRIMARY KEY CHECK (length(`peer_id`) > 0),
    `state` INTEGER NOT NULL CHECK (`state` IN (1, 2, 3, 4)),
    `request_id` BLOB,
    CHECK ((`state` IN (3, 4) AND `request_id` IS NULL)
        OR (`state` IN (1, 2) AND length(`request_id`) = 16))
) STRICT;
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
CREATE TABLE `chat_messages` (
    `arrival_order` INTEGER PRIMARY KEY AUTOINCREMENT,
    `group_id` BLOB NOT NULL CHECK (length(`group_id`) > 0),
    `author` TEXT NOT NULL CHECK (length(`author`) > 0),
    `message_id` BLOB NOT NULL CHECK (length(`message_id`) = 16),
    `text` BLOB,
    `original_digest` BLOB CHECK (`original_digest` IS NULL OR length(`original_digest`) = 32),
    `edited` INTEGER NOT NULL CHECK (`edited` IN (0, 1)),
    `deleted` INTEGER NOT NULL CHECK (`deleted` IN (0, 1)),
    `forwarded` INTEGER NOT NULL DEFAULT 0 CHECK (`forwarded` IN (0, 1)),
    `last_hlc` INTEGER,
    `last_device` BLOB,
    `last_operation` BLOB CHECK (`last_operation` IS NULL OR length(`last_operation`) = 16),
    `original_hlc` INTEGER CHECK (`original_hlc` IS NULL OR `original_hlc` >= 0),
    `unread` INTEGER NOT NULL DEFAULT 0 CHECK (`unread` IN (0, 1)),
    -- Own current content: pending=0, node-accepted=1, device-received=2.
    `delivery_generation` BLOB CHECK (`delivery_generation` IS NULL OR length(`delivery_generation`) = 16),
    `delivery_state` INTEGER CHECK (`delivery_state` IS NULL OR `delivery_state` IN (0, 1, 2)),
    CHECK ((`delivery_generation` IS NULL) = (`delivery_state` IS NULL)),
    CHECK ((`last_hlc` IS NULL AND `last_device` IS NULL AND `last_operation` IS NULL)
        OR (`last_hlc` IS NOT NULL AND `last_device` IS NOT NULL AND `last_operation` IS NOT NULL)),
    CHECK ((`deleted` = 0 AND `text` IS NOT NULL AND `original_digest` IS NOT NULL)
        OR (`deleted` = 1 AND `text` IS NULL)),
    UNIQUE (`group_id`, `author`, `message_id`)
) STRICT;
CREATE TABLE `chat_attachments` (
    `media_kind` INTEGER NOT NULL DEFAULT 1 CHECK (`media_kind` IN (1, 2)),
    `group_id` BLOB NOT NULL CHECK (length(`group_id`) > 0),
    `author` TEXT NOT NULL CHECK (length(`author`) > 0),
    `message_id` BLOB NOT NULL CHECK (length(`message_id`) = 16),
    `original_hlc` INTEGER NOT NULL CHECK (`original_hlc` >= 0),
    `descriptor` BLOB NOT NULL CHECK (length(`descriptor`) > 0),
    `forwarded` INTEGER NOT NULL CHECK (`forwarded` IN (0, 1)),
    `unread` INTEGER NOT NULL CHECK (`unread` IN (0, 1)),
    `delivery_generation` BLOB CHECK (`delivery_generation` IS NULL OR length(`delivery_generation`) = 16),
    `delivery_state` INTEGER CHECK (`delivery_state` IS NULL OR `delivery_state` IN (0, 1, 2)),
    CHECK ((`delivery_generation` IS NULL) = (`delivery_state` IS NULL)),
    PRIMARY KEY (`group_id`, `author`, `message_id`)
) STRICT;
CREATE TABLE `chat_operations` (
    `group_id` BLOB NOT NULL,
    `author` TEXT NOT NULL,
    `operation_id` BLOB NOT NULL CHECK (length(`operation_id`) = 16),
    `target_id` BLOB NOT NULL CHECK (length(`target_id`) = 16),
    `device` BLOB NOT NULL CHECK (length(`device`) = 32),
    `digest` BLOB NOT NULL CHECK (length(`digest`) = 32),
    `hlc` INTEGER NOT NULL,
    `pending` INTEGER NOT NULL CHECK (`pending` IN (0, 1)),
    `pending_text` BLOB CHECK (`pending_text` IS NULL OR length(`pending_text`) <= 65536),
    CHECK (`pending` = 1 OR `pending_text` IS NULL),
    PRIMARY KEY (`group_id`, `author`, `operation_id`)
) STRICT;
CREATE TABLE `sticker_pack_responses` (
    `peer_id` TEXT NOT NULL CHECK (length(`peer_id`) > 0),
    `pack_id` BLOB NOT NULL CHECK (length(`pack_id`) = 32),
    `last_answered_ms` INTEGER CHECK (`last_answered_ms` IS NULL OR `last_answered_ms` >= 0),
    `pending_group` BLOB CHECK (`pending_group` IS NULL OR length(`pending_group`) > 0),
    `job_token` BLOB CHECK (`job_token` IS NULL OR length(`job_token`) = 16),
    `retry_at_ms` INTEGER NOT NULL DEFAULT 0 CHECK (`retry_at_ms` >= 0),
    `attempts` INTEGER NOT NULL DEFAULT 0 CHECK (`attempts` BETWEEN 0 AND 13),
    CHECK ((`pending_group` IS NULL) = (`job_token` IS NULL)),
    PRIMARY KEY (`peer_id`, `pack_id`)
) STRICT;
CREATE TABLE `sticker_pack_requests` (
    `retry_at_ms` INTEGER NOT NULL DEFAULT 0 CHECK (`retry_at_ms` >= 0),
    `attempts` INTEGER NOT NULL DEFAULT 0 CHECK (`attempts` BETWEEN 0 AND 13),
    `failure` INTEGER CHECK (`failure` IS NULL OR `failure` IN (1, 2, 3, 4)),
    `answer` BLOB CHECK (`answer` IS NULL OR length(`answer`) BETWEEN 1 AND 2048),
    `peer_id` TEXT NOT NULL CHECK (length(`peer_id`) > 0),
    `pack_id` BLOB NOT NULL CHECK (length(`pack_id`) = 32),
    `sticker_hash` BLOB NOT NULL CHECK (length(`sticker_hash`) = 32),
    `request_token` BLOB NOT NULL CHECK (length(`request_token`) = 16),
    PRIMARY KEY (`peer_id`, `pack_id`)
) STRICT;
CREATE TABLE `sticker_recents` (
    `pack_id` BLOB NOT NULL CHECK (length(`pack_id`) = 32),
    `sticker_hash` BLOB NOT NULL CHECK (length(`sticker_hash`) = 32),
    `emoji` TEXT NOT NULL CHECK (length(`emoji`) BETWEEN 1 AND 64),
    `used_hlc` INTEGER NOT NULL CHECK (`used_hlc` >= 0),
    PRIMARY KEY (`pack_id`, `sticker_hash`, `emoji`)
) STRICT;
CREATE TABLE `sticker_shared_packs` (
    `peer_id` TEXT NOT NULL CHECK (length(`peer_id`) > 0),
    `pack_id` BLOB NOT NULL CHECK (length(`pack_id`) = 32),
    PRIMARY KEY (`peer_id`, `pack_id`)
) STRICT;
CREATE TABLE `sticker_uploads` (
    `kind` INTEGER NOT NULL CHECK (`kind` IN (1, 2)),
    `reservation` BLOB NOT NULL CHECK (length(`reservation`) = 16),
    `hash` BLOB NOT NULL CHECK (length(`hash`) = 32),
    `descriptor` BLOB NOT NULL CHECK (length(`descriptor`) BETWEEN 1 AND 2048),
    `charge` INTEGER NOT NULL CHECK (`charge` BETWEEN 85 AND CASE `kind` WHEN 1 THEN 16777216 ELSE 31457280 END),
    `created` INTEGER NOT NULL CHECK (`created` >= 0),
    `expires` INTEGER NOT NULL,
    `ready` INTEGER NOT NULL CHECK (`ready` IN (0, 1)),
    CHECK (`expires` = `created` + CASE `ready` WHEN 1 THEN 604800 ELSE 691200 END),
    PRIMARY KEY (`kind`, `hash`)
) STRICT;
CREATE TABLE `chat_cleared` (
    `group_id` BLOB NOT NULL,
    `author` TEXT NOT NULL,
    `message_id` BLOB NOT NULL CHECK (length(`message_id`) = 16),
    `cleared_at_ms` INTEGER NOT NULL CHECK (`cleared_at_ms` >= 0),
    PRIMARY KEY (`group_id`, `author`, `message_id`)
) STRICT;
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
WHEN NOT EXISTS (SELECT 1 FROM `chat_messages` WHERE `group_id` = NEW.`group_id` AND `author` = NEW.`author` AND `message_id` = NEW.`message_id` AND `deleted` = 0)
     AND NOT EXISTS (SELECT 1 FROM `chat_attachments` WHERE `group_id` = NEW.`group_id` AND `author` = NEW.`author` AND `message_id` = NEW.`message_id`)
BEGIN
    SELECT RAISE(ABORT, 'missing reaction target');
END;
CREATE TRIGGER `chat_reactions_target_update` BEFORE UPDATE OF `group_id`, `author`, `message_id` ON `chat_reactions`
WHEN NOT EXISTS (SELECT 1 FROM `chat_messages` WHERE `group_id` = NEW.`group_id` AND `author` = NEW.`author` AND `message_id` = NEW.`message_id` AND `deleted` = 0)
     AND NOT EXISTS (SELECT 1 FROM `chat_attachments` WHERE `group_id` = NEW.`group_id` AND `author` = NEW.`author` AND `message_id` = NEW.`message_id`)
BEGIN
    SELECT RAISE(ABORT, 'missing reaction target');
END;
CREATE TRIGGER `chat_reactions_cleared` AFTER INSERT ON `chat_cleared`
BEGIN
    DELETE FROM `chat_reactions` WHERE `group_id` = NEW.`group_id` AND `author` = NEW.`author` AND `message_id` = NEW.`message_id`;
END;
CREATE TRIGGER `chat_reactions_text_deleted` AFTER UPDATE OF `deleted` ON `chat_messages` WHEN NEW.`deleted` = 1
BEGIN
    DELETE FROM `chat_reactions` WHERE `group_id` = NEW.`group_id` AND `author` = NEW.`author` AND `message_id` = NEW.`message_id`;
END;
CREATE TRIGGER `chat_reactions_media_deleted` AFTER DELETE ON `chat_attachments`
BEGIN
    DELETE FROM `chat_reactions` WHERE `group_id` = OLD.`group_id` AND `author` = OLD.`author` AND `message_id` = OLD.`message_id`;
END;
CREATE TRIGGER `chat_reactions_text_removed` AFTER DELETE ON `chat_messages`
BEGIN
    DELETE FROM `chat_reactions` WHERE `group_id` = OLD.`group_id` AND `author` = OLD.`author` AND `message_id` = OLD.`message_id`;
END;
CREATE TABLE `peers` (
    `peer_id` TEXT PRIMARY KEY NOT NULL,
    `blocked` INTEGER NOT NULL DEFAULT 0 CHECK (`blocked` IN (0, 1)),
    `muted` INTEGER NOT NULL DEFAULT 0 CHECK (`muted` IN (0, 1)),
    `local_name` TEXT NOT NULL DEFAULT '',
    `seen_devices` BLOB,
    `seen_version` INTEGER,
    `seen_version_exact` BLOB CHECK (`seen_version_exact` IS NULL OR length(`seen_version_exact`) = 8),
    `verified` INTEGER NOT NULL DEFAULT 0 CHECK (`verified` IN (0, 1)),
    `new_device` INTEGER NOT NULL DEFAULT 0 CHECK (`new_device` IN (0, 1)),
    `blocked_hlc` INTEGER NOT NULL DEFAULT 0,
    `muted_hlc` INTEGER NOT NULL DEFAULT 0,
    `name_hlc` INTEGER NOT NULL DEFAULT 0,
    `favorite` INTEGER NOT NULL DEFAULT 0 CHECK (`favorite` IN (0, 1)),
    `favorite_hlc` INTEGER NOT NULL DEFAULT 0,
    `blocked_device` BLOB NOT NULL DEFAULT x'',
    `muted_device` BLOB NOT NULL DEFAULT x'',
    `name_device` BLOB NOT NULL DEFAULT x'',
    `favorite_device` BLOB NOT NULL DEFAULT x'',
    `note` TEXT NOT NULL DEFAULT '',
    `note_hlc` INTEGER NOT NULL DEFAULT 0,
    `note_device` BLOB NOT NULL DEFAULT x''
) STRICT;
CREATE TABLE `presence` (
    `peer_id` TEXT PRIMARY KEY NOT NULL,
    `sent_ms` INTEGER CHECK (`sent_ms` >= 0),
    `received_hlc` INTEGER CHECK (`received_hlc` >= 0)
) STRICT;
CREATE TABLE `read_marks` (
    `group_id` BLOB NOT NULL CHECK (length(`group_id`) > 0),
    `peer_id` TEXT NOT NULL CHECK (length(`peer_id`) > 0),
    `sent_up_to` BLOB CHECK (`sent_up_to` IS NULL OR length(`sent_up_to`) = 16),
    `received_up_to` BLOB CHECK (`received_up_to` IS NULL OR length(`received_up_to`) = 16),
    PRIMARY KEY (`group_id`, `peer_id`)
) STRICT;
