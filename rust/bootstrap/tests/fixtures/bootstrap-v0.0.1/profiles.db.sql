-- Exported from the original v0.0.1 compatibility fixture.
PRAGMA user_version = 0;
PRAGMA application_id = 0;
BEGIN TRANSACTION;
CREATE TABLE `keypackages` (
             `hash` BLOB NOT NULL,
             `owner` BLOB NOT NULL,
             `mailbox` BLOB NOT NULL,
             `record` BLOB NOT NULL,
             `slot` INTEGER NOT NULL,
             `last_resort` INTEGER NOT NULL,
             `revision` INTEGER NOT NULL,
             `expires` INTEGER NOT NULL,
             `consumed` INTEGER NOT NULL DEFAULT 0,
             `size` INTEGER NOT NULL,
             PRIMARY KEY (`owner`, `mailbox`, `hash`)
         );
CREATE TABLE `profiles` (
         `peer_id` TEXT PRIMARY KEY,
         `record` BLOB NOT NULL,
         `live` INTEGER NOT NULL,
         `last_seen` INTEGER NOT NULL
     );
INSERT INTO "profiles" VALUES('b600306cfa76723fdec395e53a9b3d9fdb78b1e2d7a23c32fcbcd2dc6d0c4092',X'0A20197F6B23E16C8532C6ABC838FACD5EA789BE0C76B2920334039BFA8B3D368D6112250801D20119426F6F7473747261702072656C6561736520666978747572658802C60FA002011A402082AF9582944A2F761FDE1F21CB9699387A2E58BCF235E773106EB03D2C4F90854E8AB7CFF3C727DAB1B648FFCFAE6AE3969C6DCBD9E2A2D363E52DFDAB0900',1,1797360000);
CREATE INDEX `profiles_seen` ON `profiles` (`last_seen`);
CREATE INDEX `keypackages_mailbox`
             ON `keypackages` (`owner`, `mailbox`, `slot`, `last_resort`, `consumed`, `expires`);
CREATE INDEX `keypackages_expiry` ON `keypackages` (`expires`);
COMMIT;
