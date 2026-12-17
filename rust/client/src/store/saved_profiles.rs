//! Read-only projection of saved profiles for local collection search.
use super::{collect_bounded, Error, Store, MAX_RESULT_ROWS};
use crate::local_collection;

impl Store {
    /// Pages unblocked saved peers by their full IDs and private local names.
    ///
    /// # Errors
    /// Returns database errors if the owner-bound snapshot cannot be read.
    pub fn saved_profile_page(
        &self,
        query: &str,
        cursor: Option<&local_collection::Cursor>,
    ) -> Result<local_collection::Page, Error> {
        let mut statement = self.db.prepare(
            "SELECT `peer_id`, `local_name` FROM `peers`
             WHERE `favorite` = 1 AND `blocked` = 0 ORDER BY `peer_id`",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(local_collection::Entry {
                target: row.get(0)?,
                label: row.get(1)?,
            })
        })?;
        let entries = collect_bounded(rows, MAX_RESULT_ROWS)?;
        Ok(local_collection::page(&entries, query, cursor))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::PeerChange;
    use dyapp_identity::Identity;
    use dyapp_messaging::hlc::Timestamp;

    #[test]
    fn saved_pages_search_off_page_names_and_exclude_blocked_peers() {
        let directory = dyapp_test_support::test_dir().unwrap();
        let owner = Identity::try_generate().unwrap();
        let store = Store::open(&directory.path().join("saved.db"), &owner).unwrap();
        let peers: Vec<_> = (0..34).map(|index| format!("{index:064x}")).collect();

        for peer in &peers {
            store
                .apply_peer_change(
                    peer,
                    &PeerChange::Favorite(true),
                    Timestamp::new(1_000, 0),
                    &[],
                )
                .unwrap();
        }
        let target = &peers[32];
        store.set_local_name(target, "Личное имя").unwrap();
        store.set_local_name(&peers[33], "Личное имя").unwrap();
        store.set_blocked(&peers[33], true).unwrap();

        let first = store.saved_profile_page("", None).unwrap();
        assert_eq!((first.total, first.number, first.pages), (33, 1, 2));
        assert_eq!(first.entries.len(), 32);
        let last = store.saved_profile_page("", first.next.as_ref()).unwrap();
        assert_eq!(last.entries[0].target, *target);
        assert_eq!(
            store
                .saved_profile_page("", last.previous.as_ref())
                .unwrap(),
            first
        );

        for query in [target.as_str(), "  личное ИМЯ  "] {
            let found = store
                .saved_profile_page(query, first.next.as_ref())
                .unwrap();
            assert_eq!((found.total, found.matched, found.number), (33, 1, 1));
            assert_eq!(found.entries[0].target, *target);
            assert!(found.next.is_none());
        }
        assert!(store.due_outbound(0).unwrap().is_empty());
    }
}
