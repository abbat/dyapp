use std::path::Path;

use dyapp_client::identity_slots::{Credential, KeyRemover, RemovalOutcome, Slot};
use dyapp_client::session::Session;
use dyapp_identity::network::{self, Settings};
use dyapp_identity::{sha256, Identity};

use crate::legacy_quarantine::{pending_proof, quarantine, Proof};
use crate::slots::{Opened, LEGACY};

fn legacy_identity(
    root: &Path,
    expected_peer: Option<&str>,
) -> Result<(dyapp_client::identity_slots::Slot, Identity), String> {
    let candidate = crate::slots::Slot {
        id: LEGACY.into(),
        dir: root.to_path_buf(),
        mode: Some("file"),
        state: crate::slots::State::Ready,
    };
    let Opened::Ready(_, identity) = crate::slots::inspect(root, candidate)? else {
        return Err("revocationUnconfirmed".into());
    };
    let slot = dyapp_client::identity_slots::Slot {
        id: LEGACY.into(),
        dir: root.to_path_buf(),
        storage: Some(dyapp_client::identity_slots::Storage::File),
        state: dyapp_client::identity_slots::State::Ready,
    };
    if expected_peer != Some(identity.peer_id().as_str()) {
        return Err("peerMismatch".into());
    }
    Ok((slot, identity))
}

fn erase_credentials(slot: &Slot) -> Result<(), String> {
    let keys = crate::slot_keys::Keys;
    for role in [Credential::Seal, Credential::Device, Credential::Identity] {
        if keys.credential_present(slot, role)? {
            keys.erase_credential(slot, role)?;
        }
        if keys.credential_present(slot, role)? {
            return Err("credential remains after erasure".into());
        }
    }
    Ok(())
}

async fn prove(root: &Path, expected_peer: Option<&str>) -> Result<(Slot, Proof), String> {
    let (slot, identity) = legacy_identity(root, expected_peer)?;
    let store = crate::chats::open(root, &identity)?;
    let device = crate::device_key(root, root, &identity)?;
    let seal_key = crate::sealing_key(root, root, &store)?;
    let scores = dyapp_client::contact_verification::scores(root).map_err(|e| e.to_string())?;
    let session = Session::open_or_create_with_scores(store, &identity, &device, &seal_key, scores)
        .map_err(|error| error.to_string())?;
    let active = network::load(root, Settings::Active)
        .map_err(|error| error.to_string())?
        .ok_or("notConnected")?;
    let mut node = crate::profile::connect_at(root, &active).await?;
    let revoked = session
        .probe_mailbox_revocation(&mut node, &device)
        .await
        .map_err(|error| error.to_string())?;
    if !revoked {
        return Err("revocationUnconfirmed".into());
    }
    let proof = Proof {
        root: root.to_path_buf(),
        owner: identity.peer_id(),
        device: device.peer_id(),
        digest: sha256(seal_key.as_ref()),
    };
    Ok((slot, proof))
}

pub(crate) async fn remove(
    root: &Path,
    expected_peer: Option<&str>,
) -> Result<RemovalOutcome, String> {
    let expected = expected_peer.ok_or("peerMismatch")?;
    if let Some(proof) = pending_proof(root)? {
        if expected != proof.owner {
            return Err("peerMismatch".into());
        }
        quarantine(&proof)?;
        return Ok(RemovalOutcome {
            durability_detail: None,
        });
    }
    let (slot, proof) = prove(root, expected_peer).await?;
    erase_credentials(&slot)?;
    quarantine(&proof)?;
    Ok(RemovalOutcome {
        durability_detail: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity(root: &Path) -> Identity {
        let identity = Identity::try_generate().unwrap();
        std::fs::create_dir_all(root).unwrap();
        std::fs::write(root.join("identity.key"), identity.secret().as_ref()).unwrap();
        std::fs::write(root.join("identity-storage"), b"file\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(
                root.join("identity.key"),
                std::fs::Permissions::from_mode(0o600),
            )
            .unwrap();
        }
        identity
    }

    #[test]
    fn legacy_identity_requires_the_exact_root_and_peer() {
        let temp = dyapp_test_support::test_dir().unwrap();
        let root = temp.path();
        let identity = identity(root);
        let peer = identity.peer_id();
        let (_, opened) = legacy_identity(root, Some(&peer)).unwrap();
        assert_eq!(opened.peer_id(), peer);
        assert!(legacy_identity(root, Some("other")).is_err());
        let other = temp.path().join("other");
        assert!(legacy_identity(&other, Some(&peer)).is_err());
    }

    #[test]
    fn file_credentials_are_erased_and_repeatable() {
        let temp = dyapp_test_support::test_dir().unwrap();
        let root = temp.path();
        let identity = identity(root);
        let slot = Slot {
            id: LEGACY.into(),
            dir: root.to_path_buf(),
            storage: Some(dyapp_client::identity_slots::Storage::File),
            state: dyapp_client::identity_slots::State::Ready,
        };
        std::fs::write(root.join("device.key"), identity.secret().as_ref()).unwrap();
        std::fs::write(root.join("seal.key"), identity.secret().as_ref()).unwrap();
        erase_credentials(&slot).unwrap();
        assert!(!root.join("identity.key").exists());
        assert!(!root.join("device.key").exists());
        assert!(!root.join("seal.key").exists());
        erase_credentials(&slot).unwrap();
    }

    #[test]
    fn completed_journal_does_not_require_an_identity_or_network() {
        let temp = dyapp_test_support::test_dir().unwrap();
        let root = temp.path();
        let proof = Proof {
            root: root.to_path_buf(),
            owner: "owner".into(),
            device: "device".into(),
            digest: sha256(b"seal"),
        };
        quarantine(&proof).unwrap();
        let outcome = tauri::async_runtime::block_on(remove(root, Some("owner"))).unwrap();
        assert_eq!(outcome.durability_detail, None);
        assert_eq!(
            tauri::async_runtime::block_on(remove(root, Some("other"))).unwrap_err(),
            "peerMismatch"
        );
    }
}
