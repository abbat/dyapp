use super::{ok, Envelope, Error, Node};
use dyapp_p2p_net::proto::{self, mailbox_request, Status};
use prost::Message as _;
use std::collections::HashSet;

/// One bounded group-topic page from a single node.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GroupTopicPage {
    /// Envelopes in this node's sequence order.
    pub envelopes: Vec<Envelope>,
    /// Whether this node has another page.
    pub more: bool,
    /// Last sequence for the next request to this same node.
    pub next_seq: Option<u64>,
    /// A nonzero cursor's topic has no unexpired messages left.
    pub expired: bool,
}

impl Node {
    /// Fetch one group page using the 32-byte epoch topic as the read capability.
    /// This never acknowledges or deletes shared messages.
    ///
    /// # Errors
    /// Returns input, request/status, malformed-envelope, wrong-topic or cursor-progress errors.
    pub async fn fetch_group(
        &mut self,
        topic: &[u8],
        after_seq: u64,
        limit: u32,
    ) -> Result<GroupTopicPage, Error> {
        if topic.len() != 32 || !(1..=100).contains(&limit) {
            return Err(Error::Input("bad group topic or page limit"));
        }
        let response = self
            .mailbox(mailbox_request::Request::GroupFetch(proto::GroupFetch {
                topic: topic.to_vec(),
                after_seq,
                limit,
            }))
            .await?;
        if response.status == i32::from(Status::NotFound) && after_seq > 0 {
            return Ok(GroupTopicPage {
                expired: true,
                ..GroupTopicPage::default()
            });
        }
        ok(response.status)?;
        let envelopes = response
            .envelopes
            .iter()
            .map(|record| {
                let envelope = proto::Envelope::decode(record.payload.as_slice())
                    .map_err(|_| Error::Reply("bad group envelope"))?;
                if envelope.mailbox != topic || envelope.id.len() != 16 {
                    return Err(Error::Reply("group envelope topic or ID mismatch"));
                }
                Ok(Envelope {
                    id: envelope.id,
                    sender_key: record.public_key.clone(),
                    ciphertext: envelope.ciphertext,
                })
            })
            .collect::<Result<_, Error>>()?;
        if response.more && response.next_seq <= after_seq {
            return Err(Error::Reply("group cursor did not advance"));
        }
        Ok(GroupTopicPage {
            envelopes,
            more: response.more,
            next_seq: (response.next_seq != 0).then_some(response.next_seq),
            expired: false,
        })
    }
}

/// Merge envelopes from independent nodes, dropping repeated message IDs in first-seen order.
pub fn dedup_group_envelopes(envelopes: impl IntoIterator<Item = Envelope>) -> Vec<Envelope> {
    let mut seen = HashSet::new();
    envelopes
        .into_iter()
        .filter(|envelope| seen.insert(envelope.id.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cross_node_envelopes_deduplicate_by_message_id() {
        let envelope = |id, ciphertext| Envelope {
            id: vec![id; 16],
            sender_key: vec![1; 32],
            ciphertext: vec![ciphertext],
        };
        let merged = dedup_group_envelopes([envelope(1, 1), envelope(2, 2), envelope(1, 9)]);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].ciphertext, vec![1]);
        assert_eq!(merged[1].ciphertext, vec![2]);
    }
}
