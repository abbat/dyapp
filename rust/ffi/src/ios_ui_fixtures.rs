//! Fixture setup for isolated native iOS UI tests.

use crate::profile_network::on_network_stack;
use crate::{CoreError, FoundProfile, IdentityKey, SearchEmployer};
use dyapp_client::search::Employer;
use dyapp_client::store::Store;
use dyapp_client::{Error as ClientError, Node};
use dyapp_identity::network::{self, Network, Settings};
use dyapp_identity::Identity;
use dyapp_p2p_net::{proto::Status, Protocols};
use dyapp_profile::Profile;
use std::{path::Path, sync::Arc};

/// Populate a fresh test slot with a hidden draft and an old pending withdrawal.
///
/// # Errors
/// Returns an error if the test slot already has a draft or fixture storage fails.
#[uniffi::export]
#[expect(
    clippy::needless_pass_by_value,
    reason = "UniFFI lifts owned arguments across the native language boundary"
)]
pub fn seed_legacy_search_hide(dir: String, key: Arc<IdentityKey>) -> Result<(), CoreError> {
    let database = Path::new(&dir).join("client.db");
    let owner = &key.identity;
    let store = Store::open_existing(&database, owner).map_err(failed)?;
    if store.profile_draft().map_err(failed)?.is_some() {
        return Err(CoreError::Failed("Expected a fresh fixture slot".into()));
    }
    network::save(
        Path::new(&dir),
        Settings::Active,
        &Network {
            // The Apple CI endpoint accepts TCP but never completes a peer handshake.
            seeds: vec!["127.0.0.1:33447".into()],
            name: String::new(),
        },
    )
    .map_err(failed)?;
    store
        .save_profile_draft(&Profile {
            version: 2,
            name: "Original private draft".into(),
            ..Default::default()
        })
        .map_err(failed)?;
    store.set_profile_hidden(true).map_err(failed)?;
    store
        .hold_search_profile(&Profile::tombstone(2, 0, 0).sign(owner))
        .map_err(failed)
}

/// Filter a fixed verified sample through the same local employer predicate as a live search.
///
/// # Errors
/// Returns an error if a fixture identity or signed profile cannot be constructed.
#[uniffi::export]
pub fn ios_employer_sample(employer: SearchEmployer) -> Result<Vec<FoundProfile>, CoreError> {
    let entries = [("Acme  Corp", "DE"), ("Other", "IT"), ("", "FR")];
    let mut verified = Vec::new();
    for (company, country) in entries {
        let owner = Identity::try_generate().map_err(failed)?;
        let profile = Profile {
            version: 1,
            company: company.into(),
            country: country.into(),
            ..Profile::default()
        };
        verified.push(dyapp_profile::verify(&profile.sign(&owner)).map_err(failed)?);
    }
    Employer::from(employer).retain(&mut verified);
    Ok(verified.iter().map(FoundProfile::from).collect())
}

/// Publish two signed place profiles on the suite-owned loopback node.
///
/// # Errors
/// Returns an error if the node or fixture cannot be prepared or rejects a publication.
#[uniffi::export]
pub fn seed_ios_place_profiles() -> Result<(), CoreError> {
    on_network_stack(|| {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(failed)?;
        runtime.block_on(async {
            for (seed, place) in [(71, "2950159"), (72, "2867714")] {
                Box::pin(seed_place(&Identity::from_secret(&[seed; 32]), place)).await?;
            }
            Ok(())
        })
    })
}

async fn seed_place(owner: &Identity, place: &str) -> Result<(), CoreError> {
    let address = "/ip4/127.0.0.1/tcp/33445".parse().map_err(failed)?;
    let mut node = Node::connect(address, Arc::new(Protocols::public()))
        .await
        .map_err(failed)?;
    let profile = place_profile(owner, place)?;
    let record = profile.sign(owner);
    Box::pin(publish_place(&mut node, owner, profile, record)).await
}

fn place_profile(owner: &Identity, place: &str) -> Result<Profile, CoreError> {
    let bits = 4;
    let nonce = dyapp_profile::solve(&owner.public_key(), bits, 0, 4096)
        .map_err(|_| CoreError::Failed("Fixture proof exhausted".into()))?;
    Ok(Profile {
        version: 1,
        country: "DE".into(),
        place: place.into(),
        pow_bits: bits,
        pow_nonce: nonce,
        ..Profile::default()
    })
}

async fn publish_place(
    node: &mut Node,
    owner: &Identity,
    profile: Profile,
    record: dyapp_identity::SignedRecord,
) -> Result<(), CoreError> {
    match node.publish_profile(record.clone()).await {
        Ok(()) => {}
        Err(ClientError::Status(Status::Stale)) => {
            if node
                .get_profile(&owner.peer_id())
                .await
                .map_err(failed)?
                .profile
                != profile
            {
                return Err(CoreError::Failed(
                    "Place fixture differs from signed readback".into(),
                ));
            }
        }
        Err(error) => return Err(failed(error)),
    }
    match node.search_publish(record).await {
        Ok(()) | Err(ClientError::Status(Status::Stale)) => Ok(()),
        Err(error) => Err(failed(error)),
    }
}

fn failed(error: impl std::fmt::Display) -> CoreError {
    CoreError::Failed(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::{seed_legacy_search_hide, Arc, IdentityKey, Store};

    #[test]
    fn place_fixtures_have_distinct_verified_owners_and_exact_place_ids() {
        let berlin = super::Identity::from_secret(&[71; 32]);
        let munich = super::Identity::from_secret(&[72; 32]);
        assert_ne!(berlin.peer_id(), munich.peer_id());
        for (owner, place) in [(berlin, "2950159"), (munich, "2867714")] {
            let profile = super::place_profile(&owner, place).unwrap();
            let verified = dyapp_profile::verify(&profile.sign(&owner)).unwrap();
            assert_eq!(verified.profile, profile);
            assert_eq!(profile.country, "DE");
            assert_eq!(profile.place, place);
        }
    }

    #[tokio::test]
    async fn repeated_place_publication_requires_matching_signed_readback() {
        let owner = super::Identity::from_secret(&[71; 32]);
        let profile = super::place_profile(&owner, "2950159").unwrap();
        let server =
            crate::link_review::tests::server::Server::for_place_fixture(profile.sign(&owner));
        let address = format!("/ip4/{}", server.network.seeds[0].replace(':', "/tcp/"));
        let mut node = super::Node::connect(
            address.parse().unwrap(),
            Arc::new(super::Protocols::public()),
        )
        .await
        .unwrap();
        for place in ["2950159", "2867714"] {
            let candidate = super::place_profile(&owner, place).unwrap();
            let record = candidate.sign(&owner);
            let result = Box::pin(super::publish_place(&mut node, &owner, candidate, record)).await;
            assert_eq!(result.is_ok(), place == profile.place);
        }
    }

    #[test]
    fn seeds_only_an_existing_empty_slot_with_the_legacy_review() {
        let dir = dyapp_test_support::test_dir().unwrap();
        let directory = dir.path().to_str().unwrap().to_owned();
        let key = IdentityKey::generate().unwrap();
        assert!(seed_legacy_search_hide(directory.clone(), Arc::clone(&key)).is_err());
        let store = Store::open(&dir.path().join("client.db"), &key.identity).unwrap();
        seed_legacy_search_hide(directory.clone(), Arc::clone(&key)).unwrap();
        let active = super::network::load(dir.path(), super::Settings::Active)
            .unwrap()
            .unwrap();
        assert_eq!(active.seeds, ["127.0.0.1:33447"]);
        let draft = store.profile_draft().unwrap().unwrap();
        assert_eq!(draft.version, 2);
        assert_eq!(draft.name, "Original private draft");
        assert!(store.search_visibility().unwrap().hidden);
        assert!(store
            .prepare_search_withdrawal_recovery()
            .unwrap()
            .is_some());
        assert!(seed_legacy_search_hide(directory, key).is_err());
    }
}
