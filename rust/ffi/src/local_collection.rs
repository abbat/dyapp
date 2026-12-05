//! Wire projection only; shared Rust owns local collection matching and page bounds.
use dyapp_client::local_collection as core;

/// One unchanged local target and its optional local search label.
#[derive(uniffi::Record)]
pub struct LocalCollectionEntry {
    /// Complete identifier of the original local record.
    pub target: String,
    /// Local human-readable search label, empty when absent.
    pub label: String,
}

/// Shared-core navigation token, scoped to the query and caller's collection opening.
#[derive(uniffi::Record)]
pub struct LocalCollectionCursor {
    /// Core-normalized query that produced this cursor.
    pub query: String,
    /// Zero-based filtered offset; the core aligns and clamps it.
    pub offset: u64,
}

/// Bounded common-core projection of one local collection snapshot.
#[derive(uniffi::Record)]
pub struct LocalCollectionPage {
    /// All supplied snapshot entries, including those hidden by search.
    pub total: u64,
    /// Matching entries before selecting a page.
    pub matched: u64,
    /// One-based current page number.
    pub number: u64,
    /// Total pages; an empty result has one empty page.
    pub pages: u64,
    /// At most 32 unchanged local entries in source order.
    pub entries: Vec<LocalCollectionEntry>,
    /// Previous page cursor, absent on the first page.
    pub previous: Option<LocalCollectionCursor>,
    /// Next page cursor, absent on the last page.
    pub next: Option<LocalCollectionCursor>,
}

fn count(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

impl From<core::Cursor> for LocalCollectionCursor {
    fn from(value: core::Cursor) -> Self {
        Self {
            query: value.query,
            offset: count(value.offset),
        }
    }
}

/// Call with one authenticated local snapshot; retain its owner/opening until rendering/actions.
#[uniffi::export]
#[must_use]
#[expect(
    clippy::needless_pass_by_value,
    reason = "UniFFI lifts an owned query across the native boundary"
)]
pub fn local_collection_page(
    entries: Vec<LocalCollectionEntry>,
    query: String,
    cursor: Option<LocalCollectionCursor>,
) -> LocalCollectionPage {
    let entries: Vec<_> = entries
        .into_iter()
        .map(|entry| core::Entry {
            target: entry.target,
            label: entry.label,
        })
        .collect();
    let cursor = cursor.map(|cursor| core::Cursor {
        query: cursor.query,
        offset: usize::try_from(cursor.offset).unwrap_or(usize::MAX),
    });
    let page = core::page(&entries, &query, cursor.as_ref());
    LocalCollectionPage {
        total: count(page.total),
        matched: count(page.matched),
        number: count(page.number),
        pages: count(page.pages),
        entries: page
            .entries
            .into_iter()
            .map(|entry| LocalCollectionEntry {
                target: entry.target,
                label: entry.label,
            })
            .collect(),
        previous: page.previous.map(Into::into),
        next: page.next.map(Into::into),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries() -> Vec<LocalCollectionEntry> {
        (0..70)
            .map(|index| LocalCollectionEntry {
                target: format!("peer-{index:03}-complete-target"),
                label: if index == 69 {
                    "Robin".into()
                } else {
                    String::new()
                },
            })
            .collect()
    }

    #[test]
    fn ffi_pages_keep_full_targets_and_clamp_refresh_cursors() {
        let first = local_collection_page(entries(), String::new(), None);
        assert_eq!(first.entries.len(), 32);
        assert_eq!(first.total, 70);
        assert_eq!(first.pages, 3);
        let second = local_collection_page(entries(), String::new(), first.next);
        assert_eq!(second.number, 2);
        let third = local_collection_page(entries(), String::new(), second.next);
        assert_eq!(third.entries.len(), 6);
        assert_eq!(third.entries[0].target, "peer-064-complete-target");
        let mut shortened = entries();
        shortened.truncate(33);
        let clamped = local_collection_page(
            shortened,
            String::new(),
            Some(LocalCollectionCursor {
                query: String::new(),
                offset: 64,
            }),
        );
        assert_eq!(clamped.number, 2);
        assert_eq!(clamped.entries.len(), 1);
        assert_eq!(clamped.entries[0].target, "peer-032-complete-target");

        let found = local_collection_page(entries(), "robin".into(), third.next);
        assert_eq!(found.matched, 1);
        assert_eq!(found.number, 1);
        assert_eq!(found.entries[0].target, "peer-069-complete-target");
    }
}
