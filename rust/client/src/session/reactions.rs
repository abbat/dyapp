//! Authenticated reaction staging and submission through the common chat outbox.

use super::{Body, Error, Node, PreparedEnvelope, Session, Submission};
use crate::chat::reaction::Reaction;
use crate::store::messages::MessageKey;
use dyapp_profile::DeviceCertificate;

impl Session {
    /// Stage one reaction to an existing message with a fresh operation ID and sender HLC.
    ///
    /// # Errors
    /// Returns unknown target/group, blocked/closed chat, invalid emoji or device, MLS or storage errors.
    pub fn stage_reaction(
        &mut self,
        group_id: &[u8],
        target_author: &str,
        target: [u8; 16],
        emoji: &str,
        removed: bool,
        seal_key: &[u8; 32],
    ) -> Result<([u8; 16], Vec<PreparedEnvelope>), Error> {
        if let Some(peer) = self.partner(group_id) {
            if self.store.blocked(&peer)? {
                return Err(crate::store::Error::BlockedPeer.into());
            }
            if self.store.conversation(&peer)? != crate::store::Conversation::Open {
                return Err(Error::ConversationNotOpen);
            }
        }
        let key = MessageKey {
            group: group_id.to_vec(),
            author: target_author.to_owned(),
            id: target,
        };
        match self.store.chat_message(&key)? {
            Some(current) if !current.deleted => {}
            None if self.store.has_chat_sticker(&key)? => {}
            _ => return Err(Error::UnknownMessage),
        }
        let (operation, hlc) = self.store.draft_chat_operation(crate::now_ms())?;
        let certificate = self.certificate()?;
        let device = DeviceCertificate::decode(certificate.payload.as_slice())
            .map_err(|_| Error::Reply("bad device certificate"))?
            .device_key
            .try_into()
            .map_err(|_| Error::Reply("bad device key"))?;
        let reaction = Reaction {
            group_id: group_id.try_into().map_err(|_| Error::UnknownGroup)?,
            author: target_author.to_owned(),
            message_id: target,
            operation_id: operation,
            reactor: self.store.owner_peer_id().to_owned(),
            device,
            hlc,
            removed,
            emoji: emoji.to_owned(),
        };
        reaction.encode()?;
        let writes = self.stage_message(group_id, &Body::Reaction(Box::new(reaction)), seal_key)?;
        Ok((operation, writes))
    }

    /// Submit a staged reaction and retain its exact operation ID and bytes on queued delivery.
    ///
    /// # Errors
    /// Returns target/preflight/staging errors or the committed operation's delivery failure.
    pub async fn submit_reaction(
        &mut self,
        nodes: &mut [Node],
        group_id: &[u8],
        target_author: &str,
        target: [u8; 16],
        emoji: &str,
        removed: bool,
        seal_key: &[u8; 32],
    ) -> Result<Submission, Error> {
        let (operation, writes) =
            self.stage_reaction(group_id, target_author, target, emoji, removed, seal_key)?;
        Ok(self.submit_staged(nodes, operation, writes, seal_key).await)
    }

    /// Send a reaction only after all required node writes are accepted.
    ///
    /// # Errors
    /// Returns target/preflight/staging errors or the committed operation's delivery failure.
    pub async fn send_reaction(
        &mut self,
        nodes: &mut [Node],
        group_id: &[u8],
        target_author: &str,
        target: [u8; 16],
        emoji: &str,
        removed: bool,
        seal_key: &[u8; 32],
    ) -> Result<[u8; 16], Error> {
        self.submit_reaction(nodes, group_id, target_author, target, emoji, removed, seal_key)
            .await?
            .into_accepted()
    }
}
