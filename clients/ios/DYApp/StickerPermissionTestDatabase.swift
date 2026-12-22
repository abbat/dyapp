#if DEBUG && IOS_UI_FIXTURES && os(iOS)
    import Foundation
    import SQLite3

    // Read only from disposable simulator slots, with all fixture values bound separately.
    struct StickerPermissionTestDatabase {
        let directory: String

        func hasPermission(_ peer: String, pack: String) throws -> Bool {
            try !rows(
                "SELECT 1 FROM `sticker_shared_packs` WHERE `peer_id` = ? AND hex(`pack_id`) = ?",
                [peer, pack]
            ).isEmpty
        }

        func hasResponse(_ peer: String, pack: String) throws -> Bool {
            try !rows(
                "SELECT 1 FROM `sticker_pack_responses` WHERE `peer_id` = ? AND hex(`pack_id`) = ?",
                [peer, pack]
            ).isEmpty
        }

        func pendingWrites() throws -> Set<[String]> {
            Set(
                try rows(
                    "SELECT hex(`mailbox`), hex(`envelope_id`) FROM `outbox` WHERE `accepted_at_ms` IS NULL"
                ))
        }

        func authenticated(_ write: [String]) throws -> Bool {
            // InboxKind::StateChange records receipt regardless of pack authorization.
            try !rows(
                "SELECT 1 FROM `inbox` WHERE hex(`mailbox`) = ? AND hex(`envelope_id`) = ? AND `kind` = ?",
                write + ["2"]
            ).isEmpty
        }

        private func rows(_ sql: String, _ parameters: [String] = []) throws -> [[String]] {
            let path = URL(fileURLWithPath: directory).appendingPathComponent("client.db").path
            var database: OpaquePointer?
            let opened = sqlite3_open_v2(path, &database, SQLITE_OPEN_READONLY, nil)
            defer { sqlite3_close(database) }
            try check(opened, database)
            try check(sqlite3_busy_timeout(database, 1_000), database)
            var query: OpaquePointer?
            try check(sqlite3_prepare_v2(database, sql, -1, &query, nil), database)
            defer { sqlite3_finalize(query) }
            let copy = unsafeBitCast(-1, to: sqlite3_destructor_type.self)
            for (index, parameter) in parameters.enumerated() {
                try check(sqlite3_bind_text(query, Int32(index + 1), parameter, -1, copy), database)
            }
            var results = [[String]]()
            var status = sqlite3_step(query)
            while status == SQLITE_ROW {
                let row = try (0..<sqlite3_column_count(query)).map { column in
                    guard let text = sqlite3_column_text(query, column) else {
                        throw CocoaError(.fileReadCorruptFile)
                    }
                    return String(cString: text)
                }
                results.append(row)
                status = sqlite3_step(query)
            }
            if status != SQLITE_DONE { try check(status, database) }
            return results
        }

        private func check(_ code: Int32, _ database: OpaquePointer?) throws {
            guard code == SQLITE_OK else {
                let message = String(cString: sqlite3_errmsg(database))
                throw NSError(
                    domain: "StickerPermissionTestDatabase", code: Int(code),
                    userInfo: [NSLocalizedDescriptionKey: message])
            }
        }
    }
#endif
