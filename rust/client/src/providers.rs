//! State of one provider lookup, retained when its deadline cancels collection.

use dyapp_p2p_net::{id_has_pow, id_pow_bits, Behaviour, BehaviourEvent};
use libp2p::core::ConnectedPoint;
use libp2p::futures::StreamExt;
use libp2p::kad;
use libp2p::swarm::dial_opts::{DialOpts, PeerCondition};
use libp2p::swarm::{ConnectionId, SwarmEvent};
use libp2p::{Multiaddr, PeerId, Swarm};
use std::collections::HashSet;

#[derive(Default)]
pub(super) struct Providers {
    pub(super) found: Vec<Multiaddr>,
    pub(super) dial_failed: bool,
    pub(super) lookup_failed: bool,
    seen: HashSet<PeerId>,
    dials: HashSet<ConnectionId>,
    closing: HashSet<ConnectionId>,
    done: bool,
}

impl Providers {
    pub(super) async fn collect(
        &mut self,
        swarm: &mut Swarm<Behaviour>,
        query: kad::QueryId,
        max: usize,
    ) {
        // Drain closes: the next lookup must not use a connection that is still closing.
        while (self.found.len() < max && !(self.done && self.dials.is_empty()))
            || !self.closing.is_empty()
        {
            let event = swarm.select_next_some().await;
            self.event(swarm, query, event);
        }
    }

    pub(super) fn deadline_elapsed(&mut self) {
        self.lookup_failed |= !self.done;
        self.dial_failed |= !self.dials.is_empty();
    }

    fn note_lookup_progress(&mut self, failed: bool, last: bool) {
        self.lookup_failed |= failed;
        self.done |= last;
    }

    fn note_dial_error(&mut self, connection: ConnectionId) {
        self.dial_failed |= self.dials.remove(&connection);
    }

    fn event(
        &mut self,
        swarm: &mut Swarm<Behaviour>,
        query: kad::QueryId,
        event: SwarmEvent<BehaviourEvent>,
    ) {
        match event {
            SwarmEvent::Behaviour(BehaviourEvent::Kad(kad::Event::OutboundQueryProgressed {
                id,
                result: kad::QueryResult::GetProviders(result),
                step,
                ..
            })) if id == query => {
                self.note_lookup_progress(result.is_err(), step.last);
                self.dial(swarm, result);
            }
            SwarmEvent::ConnectionEstablished {
                connection_id,
                endpoint: ConnectedPoint::Dialer { address, .. },
                ..
            } if self.dials.remove(&connection_id) => {
                swarm.close_connection(connection_id);
                self.closing.insert(connection_id);
                self.found.push(address);
            }
            SwarmEvent::ConnectionClosed { connection_id, .. } => {
                self.closing.remove(&connection_id);
            }
            SwarmEvent::OutgoingConnectionError { connection_id, .. } => {
                self.note_dial_error(connection_id);
            }
            _ => {}
        }
    }

    fn dial(
        &mut self,
        swarm: &mut Swarm<Behaviour>,
        result: Result<kad::GetProvidersOk, kad::GetProvidersError>,
    ) {
        let Ok(kad::GetProvidersOk::FoundProviders { providers, .. }) = result else {
            return;
        };
        for provider in providers {
            if !self.seen.insert(provider) || !id_has_pow(&provider, id_pow_bits()) {
                continue;
            }
            // Even the current node needs a second connection to learn its address.
            let dial = DialOpts::peer_id(provider)
                .condition(PeerCondition::Always)
                .build();
            let connection = dial.connection_id();
            if swarm.dial(dial).is_ok() {
                self.dials.insert(connection);
            } else {
                self.dial_failed = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deadline_distinguishes_unfinished_lookup_and_dials() {
        for (done, dialing) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut providers = Providers {
                done,
                ..Providers::default()
            };
            if dialing {
                providers.dials.insert(ConnectionId::new_unchecked(1));
            }
            providers.deadline_elapsed();
            assert_eq!(providers.lookup_failed, !done);
            assert_eq!(providers.dial_failed, dialing);
        }
    }

    #[test]
    fn lookup_error_survives_later_progress_and_deadline() {
        let mut providers = Providers::default();
        providers.note_lookup_progress(true, false);
        assert!(providers.lookup_failed);
        assert!(!providers.done);

        providers.note_lookup_progress(false, true);
        assert!(providers.lookup_failed);
        assert!(providers.done);
        providers.deadline_elapsed();
        assert!(providers.lookup_failed);
        assert!(!providers.dial_failed);
    }

    #[test]
    fn only_a_tracked_dial_marks_dial_failure() {
        let mut providers = Providers::default();
        let pending = ConnectionId::new_unchecked(1);
        let unrelated = ConnectionId::new_unchecked(2);
        providers.dials.insert(pending);

        providers.note_dial_error(unrelated);
        assert!(!providers.dial_failed);
        assert!(providers.dials.contains(&pending));

        providers.note_dial_error(pending);
        assert!(providers.dial_failed);
        assert!(providers.dials.is_empty());

        providers.note_dial_error(unrelated);
        providers.deadline_elapsed();
        assert!(providers.dial_failed);
    }
}
