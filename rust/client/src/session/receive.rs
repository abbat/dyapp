//! The receive path: fetch, apply and commit each new envelope, then acknowledge and receipt.

use super::{Error, Observation, Outcome, Session, Stage, StoredMessage};
use crate::chat::{self, Body, Event, Receipt, MAX_RECEIPT_IDS};
use crate::scores;
use crate::selection::Operation;
use crate::store::messages::VerifiedChatSender;
use crate::store::{Conversation, InboxKey, InboxKind};
use crate::Node;
use dyapp_identity::Identity;
use dyapp_profile::VerifiedProfile;
use std::future::Future;

type GroupReceipts = Vec<(Vec<u8>, Vec<Vec<u8>>)>;

async fn observe_receive<T>(operation: impl Future<Output = Result<T, Error>>) -> Result<T, Error> {
    let observation = Observation::start(Stage::Receive);
    let result = operation.await;
    observation.finish(Outcome::from_session(&result));
    result
}

impl Session {
    /// Fetch the mailbox of `device_key` from the first of `nodes` by score that answers, commit each new envelope before returning it, then
    /// acknowledge every committed ID, earlier ones whose ACK was lost included, and send each
    /// group one receipt for its new envelopes. Write-token and receipt bodies are handled here
    /// and not returned; a join also asks the group for tokens. On an error, events committed so
    /// far are in the inbox history and their ACKs stay pending.
    ///
    /// # Errors
    ///
    /// Returns an error if fetching, processing or storing envelopes, handling
    /// control messages, acknowledging deliveries, or staging receipts fails.
    /// Earlier envelopes and their ACK intent may already be committed.
    pub async fn receive(
        &mut self,
        nodes: &mut [Node],
        device_key: &Identity,
        profiles: &[VerifiedProfile],
        seal_key: &[u8; 32],
    ) -> Result<Vec<Event>, Error> {
        observe_receive(async {
            let mut scores = self.scores.lock().await;
            let (at, (envelopes, _more)) = scores::first(
                &mut scores,
                nodes,
                Node::describe,
                Operation::MailboxRead,
                async |node| Ok((node.peer(), node.fetch(device_key).await?)),
            )
            .await?;
            drop(scores);
            self.process_page(nodes, device_key, profiles, seal_key, Some(at), envelopes)
                .await
        })
        .await
    }

    /// Process one bounded page and report whether another page is due on this same node.
    /// The caller schedules the continuation; each call commits inbox work before ACK.
    ///
    /// # Errors
    ///
    /// Returns an error if fetching or processing a page fails, the node omits a
    /// required continuation cursor, or cursor/inbox storage fails. Earlier
    /// envelope and ACK updates may already be committed.
    pub async fn receive_page(
        &mut self,
        nodes: &mut [Node],
        device_key: &Identity,
        profiles: &[VerifiedProfile],
        seal_key: &[u8; 32],
    ) -> Result<(Vec<Event>, bool), Error> {
        observe_receive(self.receive_page_inner(nodes, device_key, profiles, seal_key)).await
    }

    async fn receive_page_inner(
        &mut self,
        nodes: &mut [Node],
        device_key: &Identity,
        profiles: &[VerifiedProfile],
        seal_key: &[u8; 32],
    ) -> Result<(Vec<Event>, bool), Error> {
        const PAGE_LIMIT: u32 = 20;
        let now = crate::now();
        let peers: Vec<_> = nodes.iter().map(Node::peer).collect();
        let order = self.mailbox_order(nodes, &peers).await;
        let mut last = crate::Error::Status(dyapp_p2p_net::proto::Status::NotFound);
        for i in order {
            let (Some(&at), Some(node)) = (peers.get(i), nodes.get_mut(i)) else {
                continue;
            };
            let (cursor, mut unknown_owners) = self.mailbox_cursor(at, profiles)?;
            let started = std::time::Instant::now();
            let fetched = node
                .fetch_page(device_key, cursor.as_deref(), PAGE_LIMIT)
                .await;
            let page = match fetched {
                Ok(page) => page,
                Err(error) => {
                    if scores::faulty(&error) {
                        self.scores
                            .lock()
                            .await
                            .fault(at, now, Operation::MailboxRead);
                    }
                    last = error;
                    continue;
                }
            };
            self.scores
                .lock()
                .await
                .success(at, Operation::MailboxRead, started.elapsed());
            let events = self
                .process_page(
                    nodes,
                    device_key,
                    profiles,
                    seal_key,
                    Some(at),
                    page.envelopes,
                )
                .await?;
            record_unknown_owners(&events, &mut unknown_owners);
            self.save_page_cursor(at, page.more, page.next_cursor.as_deref(), &unknown_owners)?;
            return Ok((events, page.more));
        }
        Err(last.into())
    }

    fn mailbox_cursor(
        &mut self,
        node: libp2p::PeerId,
        profiles: &[VerifiedProfile],
    ) -> Result<(Option<Vec<u8>>, Vec<String>), Error> {
        let Some((cursor, owners)) = self.store.mailbox_cursor_state(node)? else {
            return Ok((None, Vec::new()));
        };
        let resolved = owners
            .iter()
            .any(|owner| profiles.iter().any(|profile| profile.peer_id == *owner));
        if resolved {
            self.store.clear_mailbox_cursor()?;
            return Ok((None, Vec::new()));
        }
        Ok((Some(cursor), owners))
    }

    async fn mailbox_order(&mut self, nodes: &[Node], peers: &[libp2p::PeerId]) -> Vec<usize> {
        let mut scores = self.scores.lock().await;
        scores.register_nodes(nodes);
        scores.ranked(peers, Operation::MailboxRead)
    }

    fn save_page_cursor(
        &mut self,
        at: libp2p::PeerId,
        more: bool,
        next: Option<&[u8]>,
        unknown_owners: &[String],
    ) -> Result<(), Error> {
        if more {
            let next = next.ok_or(crate::Error::Reply("missing mailbox cursor"))?;
            self.store
                .save_mailbox_cursor_with_unknown(at, next, unknown_owners)?;
        } else {
            self.store.clear_mailbox_cursor()?;
        }
        Ok(())
    }

    /// Fetch one bounded page from each of two distinct holders, commit their union through the
    /// normal per-envelope transactions, and acknowledge it at both. A complete `first` page that
    /// omits an ID returned by `second` counts as withholding; a partial page does not. Neither
    /// holder's continuation cursor is changed by this head check.
    ///
    /// # Errors
    /// Returns fetch, processing or ACK errors. Committed envelopes and receipts remain durable;
    /// ACKs stay pending until both holders have answered.
    pub async fn cross_check(
        &mut self,
        first: &mut Node,
        second: &mut Node,
        device_key: &Identity,
        profiles: &[VerifiedProfile],
        seal_key: &[u8; 32],
    ) -> Result<Vec<Event>, Error> {
        if first.peer() == second.peer() {
            return Err(crate::Error::Input("cross-check needs distinct holders").into());
        }
        let first_page = first.fetch_page(device_key, None, 20).await?;
        let second_page = second.fetch_page(device_key, None, 20).await?;
        let mut envelopes = first_page.envelopes;
        let held = envelopes.len();
        for envelope in second_page.envelopes {
            if !envelopes.iter().any(|known| known.id == envelope.id) {
                envelopes.push(envelope);
            }
        }
        if envelopes.len() > held && !first_page.more {
            self.scores.lock().await.fault(
                first.peer(),
                crate::now(),
                Operation::MailboxCrossCheck,
            );
        }
        envelopes.sort_by_key(|envelope| {
            dyapp_messaging::mls::epoch_of(&envelope.ciphertext)
                .ok()
                .flatten()
        });
        let events = self
            .process_union(first, second, device_key, profiles, seal_key, envelopes)
            .await?;
        Ok(events)
    }

    /// Run the persisted daily or MLS-gap check with two independent replica holders. Missing
    /// independent coverage and failures leave the schedule due; a remaining gap does the same.
    ///
    /// # Errors
    /// Returns schedule storage, fetch, processing or ACK errors; completed work stays durable.
    pub async fn cross_check_due(
        &mut self,
        replicas: &mut crate::ReplicaSet,
        device_key: &Identity,
        profiles: &[VerifiedProfile],
        seal_key: &[u8; 32],
        now: u64,
    ) -> Result<Vec<Event>, Error> {
        if !self.store.mailbox_cross_check_due(now)? {
            return Ok(Vec::new());
        }
        let Some((first, second)) = replicas.pair_mut() else {
            return Ok(Vec::new());
        };
        let events = self
            .cross_check(first, second, device_key, profiles, seal_key)
            .await?;
        if !events.iter().any(|event| matches!(event, Event::Gap(_))) {
            self.store.mailbox_cross_checked(now)?;
        }
        Ok(events)
    }

    /// Whether [`Self::receive_page`] is due again after a page that reported `more`. Once a
    /// profile resolved, the next page is the head: the owner's earlier texts wait there, and
    /// opening later ones first would push them past the ratchet's out-of-order window, refused
    /// for good. A resolved owner never stops a page again, so this cannot stall the mailbox.
    ///
    /// # Errors
    ///
    /// Returns an error if clearing the stored mailbox cursor fails.
    pub fn next_page(&self, more: bool, resolved: bool) -> Result<bool, Error> {
        if resolved {
            self.store.clear_mailbox_cursor()?;
        }
        Ok(more || resolved)
    }

    fn track_pending_join(&self, event: &Event, pending: &mut Vec<Vec<u8>>) -> Result<(), Error> {
        let Event::Joined(group) = event else {
            return Ok(());
        };
        let Some(peer) = self.partner(group) else {
            return Ok(());
        };
        if self.store.conversation(&peer)? != Conversation::Open {
            pending.push(group.clone());
        }
        Ok(())
    }

    async fn stage_incoming(
        &mut self,
        nodes: &mut [Node],
        device_key: &Identity,
        envelope: &crate::Envelope,
        profiles: &[VerifiedProfile],
        seal_key: &[u8; 32],
        key: &InboxKey,
    ) -> Result<Option<Event>, Error> {
        if let Some(event) =
            self.stage_group_join_request(&envelope.ciphertext, profiles, seal_key)?
        {
            return Ok(Some(event));
        }
        let event = self.stage_envelope(key, &envelope.ciphertext, profiles, seal_key)?;
        if matches!(event, Some(Event::Gap(_))) {
            self.store.note_mailbox_gap()?;
        }
        if matches!(event, Some(Event::ResendRequired)) {
            self.send_refusal(nodes, device_key, envelope, seal_key)
                .await?;
        }
        Ok(event)
    }

    pub(super) fn stage_group_join_request(
        &mut self,
        bytes: &[u8],
        profiles: &[VerifiedProfile],
        seal_key: &[u8; 32],
    ) -> Result<Option<Event>, Error> {
        let Ok(request) = super::groups::invites::GroupJoinRequest::decode(bytes) else {
            return Ok(None);
        };
        if let Err(error) = self.verify_group_join_request(&request, profiles, seal_key) {
            return Ok(Some(Event::Refused(error.to_string())));
        }
        self.store.save_pending_group_join_request(
            &request.group_id,
            &request.requester,
            &request.request_id,
            bytes,
        )?;
        Ok(Some(Event::GroupJoinRequest(request)))
    }

    pub(super) async fn duplicate_envelope(
        &mut self,
        nodes: &mut [Node],
        device_key: &Identity,
        envelope: &crate::Envelope,
        seal_key: &[u8; 32],
        key: &InboxKey,
        seen: &mut Vec<InboxKey>,
    ) -> Result<bool, Error> {
        if !self.store.has_inbox(key)? {
            return Ok(false);
        }
        if self.store.needs_resend(key)? {
            self.send_refusal(nodes, device_key, envelope, seal_key)
                .await?;
        }
        seen.push(*key);
        Ok(true)
    }

    async fn process_page(
        &mut self,
        nodes: &mut [Node],
        device_key: &Identity,
        profiles: &[VerifiedProfile],
        seal_key: &[u8; 32],
        at: Option<libp2p::PeerId>,
        envelopes: Vec<crate::Envelope>,
    ) -> Result<Vec<Event>, Error> {
        let mailbox = crate::mailbox(&device_key.public_key());
        let mut events = Vec::new();
        let mut seen = Vec::new();
        let mut receipts = GroupReceipts::new();
        let mut pending = self.pending_groups()?;
        for envelope in envelopes {
            // Nodes only store 16-byte IDs; leave anything else alone.
            let Ok(id) = envelope.id.as_slice().try_into() else {
                continue;
            };
            let key = InboxKey { mailbox, id };
            if self
                .duplicate_envelope(nodes, device_key, &envelope, seal_key, &key, &mut seen)
                .await?
            {
                continue;
            }
            // A join's token request may have been dropped while the chat was pending.
            if let Some(event) = self
                .stage_incoming(nodes, device_key, &envelope, profiles, seal_key, &key)
                .await?
            {
                self.track_pending_join(&event, &mut pending)?;
                let opened = self.newly_opened_group(&event, &pending)?;
                if let Some(group) = receipted_group(&event) {
                    match receipts.iter_mut().find(|(g, _)| g == group) {
                        Some((_, ids)) => ids.push(id.to_vec()),
                        None => receipts.push((group.clone(), vec![id.to_vec()])),
                    }
                }
                events.extend(self.control(nodes, device_key, event, seal_key).await?);
                if let Some(group) = opened {
                    self.request_tokens(nodes, &group, seal_key).await?;
                    pending.retain(|id| id != &group);
                }
            }
        }
        if let Some(at) = at {
            self.acknowledge_page(nodes, device_key, at, mailbox, seen)
                .await?;
        }
        self.send_receipts(nodes, mailbox, receipts, seal_key)
            .await?;
        Ok(events)
    }

    async fn process_union(
        &mut self,
        first: &mut Node,
        second: &mut Node,
        device_key: &Identity,
        profiles: &[VerifiedProfile],
        seal_key: &[u8; 32],
        envelopes: Vec<crate::Envelope>,
    ) -> Result<Vec<Event>, Error> {
        let mailbox = crate::mailbox(&device_key.public_key());
        let events = self
            .process_page(
                std::slice::from_mut(first),
                device_key,
                profiles,
                seal_key,
                None,
                envelopes,
            )
            .await?;
        let acks = self.acks(mailbox, Vec::new())?;
        for node in [first, second] {
            node.ack(device_key, acks.iter().map(|key| key.id.to_vec()).collect())
                .await?;
        }
        for key in acks {
            self.store.mark_acked(&key)?;
        }
        Ok(events)
    }

    async fn acknowledge_page(
        &mut self,
        nodes: &mut [Node],
        device_key: &Identity,
        at: libp2p::PeerId,
        mailbox: [u8; 32],
        seen: Vec<InboxKey>,
    ) -> Result<(), Error> {
        let acks = self.acks(mailbox, seen)?;
        if acks.is_empty() {
            return Ok(());
        }
        let node = nodes.iter_mut().find(|node| node.peer() == at);
        // Always found: `at` is the one of `nodes` that answered the fetch.
        if let Some(node) = node {
            node.ack(device_key, acks.iter().map(|key| key.id.to_vec()).collect())
                .await?;
            for key in &acks {
                self.store.mark_acked(key)?;
            }
        }
        Ok(())
    }

    pub(super) async fn send_refusal(
        &mut self,
        nodes: &mut [Node],
        device_key: &Identity,
        envelope: &crate::Envelope,
        seal_key: &[u8; 32],
    ) -> Result<(), Error> {
        let Some(group) = dyapp_messaging::mls::group_of(&envelope.ciphertext)? else {
            return Ok(());
        };
        if self.partner(&group).is_none() {
            return Ok(());
        }
        let body = Body::Receipt(Receipt {
            mailbox: device_key.public_key().to_vec(),
            ids: Vec::new(),
            refused: vec![envelope.id.clone()],
        });
        match self.send_body(nodes, &group, &body, seal_key).await {
            Err(Error::Client(_)) | Ok(()) => Ok(()),
            Err(error) => Err(error),
        }
    }

    // shortcut: a duplicate is not receipted again, its group is unknown here, so a lost receipt
    // costs about 35 resends over 30 days; receipt duplicates once the inbox keeps their group.
    async fn send_receipts(
        &mut self,
        nodes: &mut [Node],
        mailbox: [u8; 32],
        receipts: GroupReceipts,
        seal_key: &[u8; 32],
    ) -> Result<(), Error> {
        for (group, ids) in receipts {
            for ids in ids.chunks(MAX_RECEIPT_IDS) {
                let receipt = Body::Receipt(Receipt {
                    mailbox: mailbox.to_vec(),
                    ids: ids.to_vec(),
                    refused: Vec::new(),
                });
                // A receipt the node refused stays in the outbox for retry_due.
                match self.send_body(nodes, &group, &receipt, seal_key).await {
                    Err(Error::Client(_)) | Ok(()) => {}
                    Err(error) => return Err(error),
                }
            }
        }
        Ok(())
    }

    fn pending_groups(&self) -> Result<Vec<Vec<u8>>, Error> {
        let mut pending = Vec::new();
        for group in &self.groups {
            if let Some(peer) = self.partner(group.id()) {
                if self.store.conversation(&peer)? != Conversation::Open {
                    pending.push(group.id().to_vec());
                }
            }
        }
        Ok(pending)
    }

    fn newly_opened_group(
        &self,
        event: &Event,
        pending: &[Vec<u8>],
    ) -> Result<Option<Vec<u8>>, Error> {
        let Some(group) = receipted_group(event) else {
            return Ok(None);
        };
        if !pending.iter().any(|id| id == group) {
            return Ok(None);
        }
        let Some(peer) = self.partner(group) else {
            return Ok(None);
        };
        Ok((self.store.conversation(&peer)? == Conversation::Open).then(|| group.clone()))
    }

    /// IDs to acknowledge at `mailbox`: the `seen` duplicates and every pending ACK there.
    pub(super) fn acks(
        &self,
        mailbox: [u8; 32],
        mut seen: Vec<InboxKey>,
    ) -> Result<Vec<InboxKey>, Error> {
        for key in self.store.pending_acks()? {
            if key.mailbox == mailbox && !seen.contains(&key) {
                seen.push(key);
            }
        }
        Ok(seen)
    }

    // The ledger ignores a replay, so applying before the inbox commit is safe to repeat.
    fn apply_interaction_event(&mut self, event: &mut Event, blocked: bool) -> Result<(), Error> {
        if let Event::Interaction {
            group,
            sender,
            device,
            event: interaction,
        } = event
        {
            if !blocked {
                let wall_ms = crate::now().saturating_mul(1000);
                // Another device of this owner sent it to the other owner of the group.
                let own = sender == self.store.owner_peer_id();
                let applied = match self.partner(group) {
                    Some(peer) if own => {
                        self.store
                            .receive_own_interaction(&peer, device, *interaction, wall_ms)
                    }
                    _ => self
                        .store
                        .receive_interaction(sender, device, *interaction, wall_ms),
                };
                match applied {
                    Err(crate::store::Error::ClockSkew(_)) => {
                        *event = Event::Refused("interaction from the future".into());
                    }
                    applied => {
                        applied?;
                    }
                }
            }
        }
        Ok(())
    }

    fn apply_presence_event(&mut self, event: &mut Event, blocked: bool) -> Result<(), Error> {
        if let Event::Message {
            sender,
            body: Body::Presence { hlc },
            ..
        } = event
        {
            if !blocked && sender != self.store.owner_peer_id() {
                let wall_ms = crate::now().saturating_mul(1000);
                match self.store.receive_presence(sender, *hlc, wall_ms) {
                    Err(crate::store::Error::ClockSkew(_)) => {
                        *event = Event::Refused("presence from the future".into());
                    }
                    applied => {
                        applied?;
                    }
                }
            }
        }
        Ok(())
    }

    // A replay changes nothing: the newest change wins.
    fn apply_peer_change_event(&mut self, event: &mut Event, blocked: bool) -> Result<(), Error> {
        if let Event::Message {
            body: Body::PeerChange { peer, hlc, change },
            device: source_device,
            ..
        } = event
        {
            if !blocked {
                let wall_ms = crate::now().saturating_mul(1000);
                match self
                    .store
                    .receive_peer_change(peer, change, *hlc, wall_ms, source_device)
                {
                    Err(crate::store::Error::ClockSkew(_)) => {
                        *event = Event::Refused("change from the future".into());
                    }
                    applied => {
                        applied?;
                    }
                }
            }
        }
        Ok(())
    }

    // Only the other owner of a one-to-one chat marks own texts read; a replay changes nothing.
    fn apply_read_event(&mut self, event: &Event, blocked: bool) -> Result<(), Error> {
        if let Event::Message {
            group,
            sender,
            body: Body::Read { up_to },
            ..
        } = event
        {
            if !blocked && self.partner(group).as_ref() == Some(sender) {
                self.store.receive_read(group, sender, *up_to)?;
            }
        }
        Ok(())
    }

    fn event_admission(&self, event: &mut Event) -> Result<(Option<String>, bool), Error> {
        let mut peer = None;
        if let Event::Joined(id) = event {
            peer = self.partner(id).or_else(|| {
                self.is_own_group(id)
                    .then(|| self.store.owner_peer_id().to_owned())
            });
            match &peer {
                None => *event = Event::Refused("not a one-to-one conversation".into()),
                Some(owner) if self.store.blocked(owner)? => {
                    *event = Event::Refused("blocked owner".into());
                }
                Some(_) => {}
            }
        }
        let blocked = match event {
            Event::Message { sender, .. } | Event::Interaction { sender, .. } => {
                self.store.blocked(sender)?
            }
            _ => false,
        };
        // Until a reply or a match, a stranger's request is text only: its other bodies are
        // acked and dropped like a blocked owner's, so no token request is answered.
        let blocked = blocked
            || match event {
                Event::Message {
                    sender,
                    body:
                        Body::Attachment(_)
                        | Body::Sticker(_)
                        | Body::PackRequest(_)
                        | Body::PackAnswer(_)
                        | Body::Forwarded(_)
                        | Body::Presence { .. }
                        | Body::Read { .. }
                        | Body::TokenRequest(_),
                    ..
                } if sender != self.store.owner_peer_id() => matches!(
                    self.store.conversation(sender)?,
                    Conversation::None | Conversation::RequestReceived(_) | Conversation::Closed
                ),
                _ => false,
            }
            || self.misplaced(event);
        Ok((peer, blocked))
    }

    fn apply_chat(
        &mut self,
        bytes: &[u8],
        profiles: &[VerifiedProfile],
        seal_key: &[u8; 32],
    ) -> Result<Option<Event>, Error> {
        let device = self.device.as_ref().ok_or(Error::Invalidated)?;
        let event = match chat::apply(device, &mut self.groups, bytes, profiles) {
            Ok(None) => return Ok(None),
            Ok(Some(event)) => event,
            Err(crate::Error::Mls(dyapp_messaging::mls::Error::TooDistant)) => {
                Event::ResendRequired
            }
            Err(error) => Event::Refused(error.to_string()),
        };
        if matches!(event, Event::UnknownOwner(_)) {
            // Decrypting spent the message's secret in memory; the retry with the profile needs it.
            self.recover(seal_key)?;
        }
        Ok(Some(event))
    }

    fn stage_refused(
        &mut self,
        key: &InboxKey,
        seal_key: &[u8; 32],
        resend: bool,
    ) -> Result<bool, Error> {
        // Keep the saved MLS state and reopen it: a refused envelope must change nothing.
        let sealed = self.store.sealed_device()?.ok_or(Error::MissingSnapshot)?;
        let kind = if resend {
            InboxKind::ResendRequired
        } else {
            InboxKind::Refused
        };
        self.store.stage_inbound(&sealed, key, kind, b"", None)?;
        self.recover(seal_key).map(|()| true)
    }

    fn stage_accepted(
        &mut self,
        key: &InboxKey,
        event: &Event,
        peer: Option<&str>,
        blocked: bool,
        seal_key: &[u8; 32],
    ) -> Result<bool, Error> {
        let device = self.device.as_ref().ok_or(Error::Invalidated)?;
        let sealed = device.seal(seal_key)?;
        if !blocked {
            if let Some(shown) = self.stage_chat_message(&sealed, key, event)? {
                return Ok(shown);
            }
        }
        let (kind, payload) = inbox_payload(event, blocked);
        let joined = match (event, peer) {
            (Event::Joined(id), Some(peer)) => Some((id.as_slice(), peer)),
            _ => None,
        };
        self.store
            .stage_inbound(&sealed, key, kind, &payload, joined)?;
        Ok(true)
    }

    fn stage_chat_message(
        &mut self,
        sealed: &[u8],
        key: &InboxKey,
        event: &Event,
    ) -> Result<Option<bool>, Error> {
        let Event::Message {
            group,
            sender,
            device,
            body,
        } = event
        else {
            return Ok(None);
        };
        if !history_body(body) {
            return Ok(None);
        }
        let verified = VerifiedChatSender {
            group,
            author: sender,
            device,
        };
        if let Body::Reaction(reaction) = body {
            return self
                .store
                .stage_reaction_inbound(sealed, key, reaction, crate::now_ms())
                .map(Some)
                .map_err(Error::from);
        }
        if let Body::PackRequest(request) = body {
            self.store.stage_sticker_pack_request_inbound(
                sealed,
                key,
                verified,
                request,
                crate::now().saturating_mul(1000),
            )?;
            // Uniform receipts; control consumes this event.
            return Ok(Some(true));
        }
        if let Body::PackAnswer(answer) = body {
            self.store
                .stage_sticker_pack_answer(sealed, key, verified, answer)?;
            return Ok(Some(true));
        }
        // A text the request rules drop is acked but not shown.
        self.store
            .stage_chat_inbound(
                sealed,
                key,
                verified,
                body,
                crate::now().saturating_mul(1000),
            )
            .map(Some)
            .map_err(Error::from)
    }

    /// Apply one new envelope and commit the result with its pending ACK. A Gap, an unknown
    /// owner or group is neither recorded nor acknowledged, so it is fetched again. A blocked
    /// owner's Welcome is refused; its message advances MLS state, is acknowledged and returns
    /// `None`: no history, no receipt, no token answer.
    pub(super) fn stage_envelope(
        &mut self,
        key: &InboxKey,
        bytes: &[u8],
        profiles: &[VerifiedProfile],
        seal_key: &[u8; 32],
    ) -> Result<Option<Event>, Error> {
        let Some(mut event) = self.apply_chat(bytes, profiles, seal_key)? else {
            return Ok(None);
        };
        if matches!(event, Event::Gap(_) | Event::UnknownOwner(_)) {
            return Ok(Some(event));
        }
        let (peer, blocked) = self.event_admission(&mut event)?;
        self.apply_interaction_event(&mut event, blocked)?;
        self.apply_presence_event(&mut event, blocked)?;
        self.apply_peer_change_event(&mut event, blocked)?;
        self.apply_read_event(&event, blocked)?;
        let staged = if matches!(event, Event::Refused(_) | Event::ResendRequired) {
            self.stage_refused(key, seal_key, matches!(event, Event::ResendRequired))
        } else {
            self.stage_accepted(key, &event, peer.as_deref(), blocked, seal_key)
        };
        if staged.is_err() {
            self.device = None;
            self.groups.clear();
        }
        staged.map(|shown| (shown && !blocked).then_some(event))
    }

    /// The one other owner in a joined group.
    // shortcut: a group of three owners is refused; revisit when group chats exist.
    pub(super) fn partner(&self, id: &[u8]) -> Option<String> {
        let group = self.groups.iter().find(|group| group.id() == id)?;
        let mut others = group.members().ok()?;
        others.retain(|member| member != self.store.owner_peer_id());
        others.sort();
        others.dedup();
        match <[String; 1]>::try_from(others) {
            Ok([peer]) => Some(peer),
            Err(_) => None,
        }
    }
}

#[cfg(test)]
#[path = "receive/pack_tests.rs"]
mod pack_tests;
#[cfg(test)]
#[path = "receive/sticker_tests.rs"]
mod sticker_tests;

fn record_unknown_owners(events: &[Event], owners: &mut Vec<String>) {
    owners.extend(events.iter().filter_map(|event| match event {
        Event::UnknownOwner(owner) => Some(owner.clone()),
        _ => None,
    }));
    owners.sort();
    owners.dedup();
}

fn history_body(body: &Body) -> bool {
    body.attachment_message().is_some()
        || matches!(
            body,
            Body::Text { .. }
                | Body::Sticker(_)
                | Body::PackRequest(_)
                | Body::PackAnswer(_)
                | Body::Reaction(_)
                | Body::Edit { .. }
                | Body::Delete { .. }
        )
        || matches!(body, Body::Forwarded(inner) if matches!(inner.as_ref(), Body::Text { .. }))
}

fn inbox_payload(event: &Event, blocked: bool) -> (InboxKind, Vec<u8>) {
    match event {
        _ if blocked => (InboxKind::StateChange, Vec::new()),
        // Token, presence, read and own change bodies are acted on, not shown in history.
        Event::Message {
            body:
                Body::TokenRequest(_)
                | Body::TokenAnswer(_)
                | Body::Receipt(_)
                | Body::Presence { .. }
                | Body::Read { .. }
                | Body::PeerChange { .. },
            ..
        } => (InboxKind::StateChange, Vec::new()),
        Event::Message {
            group,
            sender,
            body,
            ..
        } => (
            InboxKind::Message,
            prost::Message::encode_to_vec(&StoredMessage {
                group: group.clone(),
                sender: sender.clone(),
                body: body.encode(),
            }),
        ),
        _ => (InboxKind::StateChange, Vec::new()),
    }
}

/// The group whose sender waits for a receipt of this committed event: any but a receipt, a
/// presence or a read receipt, which leave the outbox once a node accepts them.
fn receipted_group(event: &Event) -> Option<&Vec<u8>> {
    match event {
        Event::Message {
            body: Body::Receipt(_) | Body::Presence { .. } | Body::Read { .. },
            ..
        } => None,
        Event::Message { group, .. }
        | Event::Interaction { group, .. }
        | Event::Joined(group)
        | Event::Commit(group) => Some(group),
        _ => None,
    }
}
