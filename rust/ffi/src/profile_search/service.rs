//! Search invocation and projection over the shared core search policy.

use super::{
    failed, is_partial, ProfileSearchResult, ProfileSearcher, SearchCondition, SearchEmployer,
};
use crate::profile_network::{active_network, connect_at, on_network_stack};
use crate::{CoreError, IdentityKey};
use dyapp_client::compatibility;
use dyapp_client::contact_verification::Generation;
use dyapp_client::search::{
    self, Employer, SearchContinuation, SearchFailure, SearchResults, SEARCH_NODES,
};
use dyapp_client::store::Store;
use dyapp_identity::network::Network;
use dyapp_p2p_net::{proto, Protocols};
use std::sync::{Arc, Mutex};

/// A bound search with frozen conditions and independent per-node cursors.
#[derive(uniffi::Object)]
pub struct MobileProfileSearchPages {
    owner: Arc<ProfileSearcher>,
    generation: Generation,
    network: Network,
    query: SearchPageQuery,
    continuation: Mutex<SearchContinuation>,
}

struct SearchPageQuery {
    conditions: Vec<proto::Condition>,
    employer: Employer,
    limit: u32,
}

/// One verified result batch and whether any node can supply another page.
#[derive(uniffi::Record)]
pub struct MobileProfileSearchPage {
    /// Verified matches and failures for this request.
    pub result: ProfileSearchResult,
    /// Another bounded request may advance the same search.
    pub has_more: bool,
}

#[uniffi::export]
impl MobileProfileSearchPages {
    /// Read the first or following page, off the UI thread.
    ///
    /// # Errors
    /// Refuses a retired identity or network, a poisoned lock, and storage or connection failures.
    pub fn next_page(&self) -> Result<MobileProfileSearchPage, CoreError> {
        let operation = self.owner.bound_operation()?;
        let key = operation.key();
        let mut continuation = self.continuation.lock().map_err(failed)?;
        if !continuation.can_fetch() {
            return Err(failed("Search results are exhausted"));
        }
        let result = self.owner.execute(
            &key,
            &self.query,
            Some((&self.generation, &self.network, &mut continuation)),
        )?;
        Ok(MobileProfileSearchPage {
            result,
            has_more: continuation.has_more(),
        })
    }
}

#[uniffi::export]
impl ProfileSearcher {
    /// Search up to `limit` hits per node (0 means 50); no conditions asks for a sample, and
    /// `employer` then narrows the verified results on this device. Each call connects again, so
    /// retry is a new call; without an answering active network it fails with `notConnected`.
    ///
    /// # Errors
    ///
    /// Returns an error if locking or storage fails, saved settings are invalid,
    /// no active network answers, or the network worker fails. Individual search
    /// node failures are reported in the result's failures and partial flag.
    /// Slot-bound workers also reject a foreign key before database access.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI lifts owned arguments across the native language boundary"
    )]
    pub fn search(
        &self,
        key: Arc<IdentityKey>,
        conditions: Vec<SearchCondition>,
        employer: SearchEmployer,
        limit: u32,
    ) -> Result<ProfileSearchResult, CoreError> {
        let _operation = self.admit(Some(&key))?;
        self.execute(
            &key,
            &SearchPageQuery::new(conditions, employer, limit),
            None,
        )
    }

    /// Search this bound identity with its reopened key; hold no other identity lease.
    ///
    /// # Errors
    /// Returns an error for an unbound worker or failed admission, storage or network work.
    pub fn search_slot(
        &self,
        conditions: Vec<SearchCondition>,
        employer: SearchEmployer,
        limit: u32,
    ) -> Result<ProfileSearchResult, CoreError> {
        let operation = self.bound_operation()?;
        self.execute(
            &operation.key(),
            &SearchPageQuery::new(conditions, employer, limit),
            None,
        )
    }

    /// Start an independent, slot-bound cursor search with the given fixed filters.
    ///
    /// # Errors
    /// Returns slot admission, context capture or active network errors.
    pub fn start_search_pages(
        self: Arc<Self>,
        conditions: Vec<SearchCondition>,
        employer: SearchEmployer,
        limit: u32,
    ) -> Result<Arc<MobileProfileSearchPages>, CoreError> {
        let _operation = self.bound_operation()?;
        let generation = self.cache.lock().map_err(failed)?.generation();
        let network = active_network(&self.dir)?;
        Ok(Arc::new(MobileProfileSearchPages {
            owner: self,
            generation,
            network,
            query: SearchPageQuery::new(conditions, employer, limit),
            continuation: Mutex::default(),
        }))
    }
}

fn hidden_peers(store: &Store, owner: &str) -> Result<Vec<String>, CoreError> {
    let mut hidden = store.blocked_peers().map_err(failed)?;
    hidden.extend(store.passed_peers().map_err(failed)?);
    hidden.push(owner.to_owned());
    Ok(hidden)
}

impl SearchPageQuery {
    fn new(conditions: Vec<SearchCondition>, employer: SearchEmployer, limit: u32) -> Self {
        Self {
            conditions: conditions.into_iter().map(Into::into).collect(),
            employer: employer.into(),
            limit,
        }
    }
}

impl ProfileSearcher {
    fn execute(
        &self,
        key: &IdentityKey,
        query: &SearchPageQuery,
        paging: Option<(&Generation, &Network, &mut SearchContinuation)>,
    ) -> Result<ProfileSearchResult, CoreError> {
        // Never hold the context mutex while the shared runtime drives network/photo work.
        let generation = self.cache.lock().map_err(failed)?.generation();
        let store = Store::open(&self.dir.join("client.db"), &key.identity).map_err(failed)?;
        let hidden = hidden_peers(&store, &key.identity.peer_id())?;
        let own = store.profile_draft().map_err(failed)?.unwrap_or_default();
        let network = active_network(&self.dir)?;
        let continuation = match paging {
            Some((expected, saved, continuation)) => {
                if &network != saved || !self.cache.lock().map_err(failed)?.is_current(expected) {
                    return Err(failed("notConnected"));
                }
                Some(continuation)
            }
            None => None,
        };
        let (offered, mut failures, mut results) =
            self.query(&network, query, &hidden, continuation)?;
        query.employer.retain(&mut results.profiles);
        compatibility::rank(&own, &mut results.profiles);
        let profiles = self.admit_profiles(&generation, results.profiles)?;
        let partial = is_partial(results.partial, &failures);
        failures.extend(results.failures);
        Ok(ProfileSearchResult {
            offered,
            profiles,
            partial,
            failures: failures.into_iter().map(Into::into).collect(),
        })
    }

    fn query(
        &self,
        network: &Network,
        query: &SearchPageQuery,
        hidden: &[String],
        continuation: Option<&mut SearchContinuation>,
    ) -> Result<(Vec<u32>, Vec<SearchFailure>, SearchResults), CoreError> {
        on_network_stack(|| {
            self.runtime.block_on(async {
                let protocols = Arc::new(Protocols::new(&network.name).map_err(failed)?);
                let cache = Arc::clone(&self.cache);
                let (scores, profiles) = {
                    let cache = cache.lock().map_err(failed)?;
                    (cache.scores(), cache.profiles().clone())
                };
                let mut scores = scores.lock().await;
                let mut entry = connect_at(&self.dir, network).await?;
                let mut reached = match continuation.as_ref() {
                    Some(paging) if paging.has_more() => {
                        paging.connect(&entry, protocols, &mut scores).await
                    }
                    _ => {
                        search::connect_search_nodes_with_scores(
                            &mut entry,
                            protocols,
                            SEARCH_NODES,
                            &mut scores,
                        )
                        .await
                    }
                };
                let results = search::search_page_with_scores(
                    &mut reached.nodes,
                    &mut scores,
                    &query.conditions,
                    query.limit,
                    dyapp_profile::required_pow_bits(),
                    &profiles,
                    hidden,
                    continuation,
                )
                .await;
                Ok((reached.offered, reached.failures, results))
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::hidden_peers;
    use dyapp_client::store::Store;
    use dyapp_identity::Identity;

    #[test]
    fn search_exclusions_include_the_current_identity() {
        let dir = dyapp_test_support::test_dir().unwrap();
        let owner = Identity::from_secret(&[83; 32]);
        let blocked = Identity::from_secret(&[84; 32]).peer_id();
        let store = Store::open(&dir.path().join("client.db"), &owner).unwrap();
        store.set_blocked(&blocked, true).unwrap();
        assert_eq!(
            hidden_peers(&store, &owner.peer_id()).unwrap(),
            [blocked, owner.peer_id()]
        );
    }
}
