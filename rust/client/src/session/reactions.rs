//! Authenticated reaction staging and submission through the common chat outbox.

use super::{Body, Error, Node, PreparedEnvelope, Session, Submission};
use crate::chat::reaction::Reaction;
use crate::store::messages::MessageKey;
use dyapp_profile::DeviceCertificate;
use prost::Message as _;

impl Session {
    fn reaction_pair(&self, key: &MessageKey) -> Result<Option<String>, Error> {
        let metadata_group = self
            .groups
            .iter()
            .find(|group| group.id() == key.group)
            .map(dyapp_messaging::mls::Group::metadata_if_current)
            .transpose()?
            .is_some();
        Ok(if metadata_group {
            None
        } else {
            self.partner(key.group.as_slice())
        })
    }

    /// Stage one reaction to an existing message with a fresh operation ID and sender HLC.
    ///
    /// # Errors
    /// Returns unknown target/group, blocked/closed chat, invalid emoji or device, MLS or storage errors.
    pub fn stage_reaction(
        &mut self,
        key: &MessageKey,
        emoji: &str,
        removed: bool,
        seal_key: &[u8; 32],
    ) -> Result<([u8; 16], Vec<PreparedEnvelope>), Error> {
        let pair = self.reaction_pair(key)?;
        if let Some(peer) = pair {
            if self.store.blocked(&peer)? {
                return Err(crate::store::Error::BlockedPeer.into());
            }
            if self.store.conversation(&peer)? != crate::store::Conversation::Open {
                return Err(Error::ConversationNotOpen);
            }
        }
        match self.store.chat_message(key)? {
            Some(current) if !current.deleted => {}
            None if self.store.has_chat_sticker(key)? => {}
            _ => return Err(Error::UnknownMessage),
        }
        let (operation, hlc) = self.store.draft_chat_operation(crate::now_ms())?;
        let certificate = self.certificate()?;
        let device = DeviceCertificate::decode(certificate.payload.as_slice())
            .map_err(|_| crate::Error::Reply("bad device certificate"))?
            .device_key
            .try_into()
            .map_err(|_| crate::Error::Reply("bad device key"))?;
        let reaction = Reaction {
            group_id: key
                .group
                .clone()
                .try_into()
                .map_err(|_| Error::UnknownGroup)?,
            author: key.author.clone(),
            message_id: key.id,
            operation_id: operation,
            reactor: self.store.owner_peer_id().to_owned(),
            device,
            hlc,
            removed,
            emoji: emoji.to_owned(),
        };
        reaction.encode()?;
        let writes = self.stage_message(
            key.group.as_slice(),
            &Body::Reaction(Box::new(reaction)),
            seal_key,
        )?;
        Ok((operation, writes))
    }

    /// Submit a staged reaction and retain its exact operation ID and bytes on queued delivery.
    ///
    /// # Errors
    /// Returns target/preflight/staging errors or the committed operation's delivery failure.
    pub async fn submit_reaction(
        &mut self,
        nodes: &mut [Node],
        key: &MessageKey,
        emoji: &str,
        removed: bool,
        seal_key: &[u8; 32],
    ) -> Result<Submission, Error> {
        let (operation, writes) = self.stage_reaction(key, emoji, removed, seal_key)?;
        Ok(self.submit_staged(nodes, operation, writes, seal_key).await)
    }
}
