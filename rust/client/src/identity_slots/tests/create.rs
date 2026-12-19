use super::FIRST;
use crate::identity_slots::*;
use dyapp_identity::Identity;
use std::cell::RefCell;
use std::fs;

#[derive(Default)]
struct Writer {
    secret: RefCell<Option<[u8; 32]>>,
    fail: bool,
    mismatch: bool,
    collision: bool,
    blocked: Option<String>,
}

impl KeyReader for Writer {
    fn contains(&self, slot: &Slot) -> Result<bool, String> {
        Ok(self.collision || self.blocked.as_deref() == Some(slot.id.as_str()))
    }

    fn open(&self, _: &Slot, wrapped: Option<&[u8]>) -> Result<Option<Identity>, String> {
        let secret = wrapped
            .map(|bytes| <[u8; 32]>::try_from(bytes).unwrap())
            .or(*self.secret.borrow());
        Ok(secret.map(|mut secret| {
            if self.mismatch {
                secret[0] ^= 1;
            }
            Identity::from_secret(&secret)
        }))
    }
}

impl KeyWriter for Writer {
    fn store(&self, slot: &Slot, identity: &Identity) -> Result<Option<Vec<u8>>, String> {
        assert_eq!(fs::read(slot.dir.join("state")).unwrap(), b"pending\n");
        if self.fail {
            return Err("platform denied".into());
        }
        let secret = *identity.secret();
        *self.secret.borrow_mut() = Some(secret);
        Ok((slot.storage == Some(Storage::Wrapped)).then(|| secret.to_vec()))
    }
}

#[test]
fn all_storage_layouts_reopen_before_becoming_ready_and_selected() {
    for (layout, storage) in [
        (Layout::Desktop, Storage::File),
        (Layout::Desktop, Storage::System),
        (Layout::Android, Storage::Wrapped),
        (Layout::Ios, Storage::Wrapped),
    ] {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let root = test_dir.to_path_buf();
        let registry = Registry::new(root.clone(), layout);
        let keys = Writer::default();
        let (slot, identity, _) = registry.create(storage, &keys).unwrap();
        assert_eq!(slot.state, State::Ready);
        assert_eq!(fs::read(slot.dir.join("state")).unwrap(), b"ready\n");
        assert_eq!(active(&root, layout), Active::Selected(slot.id.clone()));
        let Resolution::Ready(opened, reopened) = registry.resolve(&keys).unwrap() else {
            panic!("created key must reopen");
        };
        assert_eq!(opened.id, slot.id);
        assert_eq!(reopened.peer_id(), identity.peer_id());
    }
}

#[test]
fn selection_reopens_the_named_identity_and_rejects_missing_or_incomplete_slots() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let root = test_dir.to_path_buf();
    let registry = Registry::new(root.clone(), Layout::Desktop);
    let keys = Writer::default();
    let (first, identity, _) = registry.create(Storage::File, &keys).unwrap();
    let (second, _, _) = registry.create(Storage::File, &keys).unwrap();
    let (selected, reopened, _) = registry.select(&first.id, &keys).unwrap();
    assert_eq!(selected.id, first.id);
    assert_eq!(reopened.peer_id(), identity.peer_id());
    assert_eq!(
        active(&root, Layout::Desktop),
        Active::Selected(first.id.clone())
    );
    assert!(registry.select("../identity.key", &keys).is_err());
    fs::write(second.dir.join("state"), b"pending\n").unwrap();
    assert!(registry.select(&second.id, &keys).is_err());
    fs::write(second.dir.join("state"), b"ready\n").unwrap();
    fs::write(second.dir.join("identity.key"), b"corrupt").unwrap();
    assert!(registry.select(&second.id, &keys).is_err());
    assert_eq!(active(&root, Layout::Desktop), Active::Selected(first.id));
}

#[cfg(feature = "ui-smoke")]
#[test]
fn unconfirmed_sync_after_selection_still_commits_the_requested_identity() {
    let directory = dyapp_test_support::test_dir().unwrap();
    let registry = Registry::new(directory.to_path_buf(), Layout::Desktop);
    let keys = Writer::default();
    let (first, original, _) = registry.create(Storage::File, &keys).unwrap();
    let (second, _, _) = registry.create(Storage::File, &keys).unwrap();
    assert_eq!(
        active(&directory, Layout::Desktop),
        Active::Selected(second.id)
    );

    let (selected, identity, durability) = registry
        .select_without_confirmed_sync(&first.id, &keys)
        .unwrap();
    assert_eq!(selected.id, first.id);
    assert_eq!(identity.peer_id(), original.peer_id());
    assert!(matches!(
        durability,
        SelectionDurability::Unconfirmed { .. }
    ));

    let reopened = Registry::new(directory.to_path_buf(), Layout::Desktop);
    let Resolution::Ready(slot, identity) = reopened.resolve(&keys).unwrap() else {
        panic!("committed identity must reopen");
    };
    assert_eq!(slot.id, first.id);
    assert_eq!(identity.peer_id(), original.peer_id());
}

#[test]
fn denial_or_reopen_mismatch_preserves_the_previous_selection_and_pending_state() {
    for keys in [
        Writer {
            fail: true,
            ..Writer::default()
        },
        Writer {
            mismatch: true,
            ..Writer::default()
        },
    ] {
        let test_dir = dyapp_test_support::test_dir().unwrap();
        let root = test_dir.to_path_buf();
        let previous = format!("{FIRST}\n");
        fs::write(root.join("active-profile"), &previous).unwrap();
        let registry = Registry::new(root.clone(), Layout::Android);
        assert!(registry.create(Storage::Wrapped, &keys).is_err());
        assert_eq!(
            fs::read(root.join("active-profile")).unwrap(),
            previous.as_bytes()
        );
        let slots = registry.list().unwrap();
        assert_eq!(slots.len(), 1);
        assert_eq!(slots[0].state, State::Pending);
    }
}

#[test]
fn reservation_skips_directory_tombstone_and_alias_collisions_without_overwriting() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let root = test_dir.to_path_buf();
    let profiles = root.join("profiles");
    let old = super::slot(&root, FIRST, b"ready\n");
    fs::write(old.join("identity.key"), b"keep old key").unwrap();
    let second = "22222222-2222-2222-2222-222222222222";
    let third = "33333333-3333-3333-3333-333333333333";
    let fourth = "44444444-4444-4444-4444-444444444444";
    let fifth = "55555555-5555-5555-5555-555555555555";
    let hidden = profiles.join(format!(".{fourth}.removed"));
    fs::create_dir(&hidden).unwrap();
    fs::write(hidden.join("client.db"), b"interrupted cleanup").unwrap();
    let tombstone = profiles.join(format!("{second}.deleting"));
    fs::write(&tombstone, b"deleting\n").unwrap();
    let keys = Writer {
        blocked: Some(third.into()),
        ..Writer::default()
    };
    let registry = Registry::new(root, Layout::Ios);
    let _guard = registry.lock().unwrap();
    let mut ids = [FIRST, second, third, fourth, fifth].into_iter();
    let reserved = registry
        .reserve_with(
            Storage::Wrapped,
            &keys,
            || Ok(ids.next().expect("collision sequence").into()),
            super::super::write::sync_directory,
        )
        .unwrap();
    assert_eq!(reserved.id, fifth);
    assert_eq!(
        fs::read(hidden.join("client.db")).unwrap(),
        b"interrupted cleanup"
    );
    assert!(!profiles.join(fourth).exists());
    assert_eq!(fs::read(old.join("identity.key")).unwrap(), b"keep old key");
    assert_eq!(fs::read(tombstone).unwrap(), b"deleting\n");
    assert!(!profiles.join(second).exists());
    assert!(!profiles.join(third).exists());
}

#[test]
fn failed_directory_sync_leaves_broken_inventory_without_changing_the_source() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let root = test_dir.to_path_buf();
    let registry = Registry::new(root.clone(), Layout::Android);
    let keys = Writer::default();
    let (source, owner, _) = registry.create(Storage::Wrapped, &keys).unwrap();
    let id = if source.id == FIRST {
        "22222222-2222-2222-2222-222222222222"
    } else {
        FIRST
    };
    let destination = root.join("profiles").join(id);
    let source_key = fs::read(source.dir.join("identity.key")).unwrap();
    let observed = std::cell::Cell::new(false);
    let guard = registry.lock().unwrap();
    let result = registry.reserve_with(
        Storage::Wrapped,
        &keys,
        || Ok(id.into()),
        |parent| {
            assert_eq!(parent, root.join("profiles"));
            assert!(destination.is_dir());
            assert!(!destination.join("state").exists());
            observed.set(true);
            Err("directory sync denied".into())
        },
    );
    assert!(observed.get());
    assert_eq!(result.unwrap_err(), "directory sync denied");
    drop(guard);
    let inventory = registry.list().unwrap();
    assert_eq!(inventory.len(), 2);
    assert!(inventory.contains(&source));
    assert_eq!(
        inventory.iter().find(|slot| slot.id == id).unwrap().state,
        State::Broken
    );
    assert_eq!(
        active(&root, Layout::Android),
        Active::Selected(source.id.clone())
    );
    assert_eq!(
        fs::read(source.dir.join("identity.key")).unwrap(),
        source_key
    );
    let Resolution::Ready(_, reopened) = registry.inspect(&source.id, &keys).unwrap() else {
        panic!("source identity must remain ready");
    };
    assert_eq!(reopened.peer_id(), owner.peer_id());
    assert!(!destination.join("identity.key").exists());
    assert!(!destination.join("state").exists());
}

#[test]
fn existing_aliases_are_not_reused_and_stranded_pointer_temps_are_not_overwritten() {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let root = test_dir.to_path_buf();
    let registry = Registry::new(root.clone(), Layout::Android);
    let collision = Writer {
        collision: true,
        ..Writer::default()
    };
    assert!(registry.create(Storage::Wrapped, &collision).is_err());
    assert_eq!(registry.list().unwrap(), [] as [Slot; 0]);
    fs::write(root.join("active-profile.tmp"), b"stranded").unwrap();
    fs::write(root.join("active-profile"), format!("{FIRST}\n")).unwrap();
    assert!(registry
        .create(Storage::Wrapped, &Writer::default())
        .is_err());
    assert_eq!(
        fs::read(root.join("active-profile.tmp")).unwrap(),
        b"stranded"
    );
    assert_eq!(
        active(&root, Layout::Android),
        Active::Selected(FIRST.into())
    );
}
