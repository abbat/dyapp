//! Canonical tag-17 reaction operations; authorization and target existence are Session concerns.

use crate::Error;
use prost::Message;

/// Maximum encoded operation size, checked before protobuf allocation.
pub const MAX_BYTES: usize = 320;
/// Ordered emoji accepted by the reaction protocol and every client picker.
pub const EMOJI: [&str; 6] = ["👍", "❤️", "😂", "😮", "😢", "🙏"];

/// One signed add or removal for a message target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reaction {
    /// Group containing the target message.
    pub group_id: [u8; 16],
    /// Author of the target message.
    pub author: String,
    /// Logical ID of the target message.
    pub message_id: [u8; 16],
    /// Unique ID of this add or removal operation.
    pub operation_id: [u8; 16],
    /// Identity adding or removing the reaction.
    pub reactor: String,
    /// Sending device public key.
    pub device: [u8; 32],
    /// Hybrid logical timestamp used for last-writer-wins convergence.
    pub hlc: u64,
    /// Whether this operation removes the reaction.
    pub removed: bool,
    /// One emoji from [`EMOJI`].
    pub emoji: String,
}

#[derive(Clone, PartialEq, Message)]
struct Wire {
    #[prost(bytes = "vec", tag = "1")]
    group_id: Vec<u8>,
    #[prost(string, tag = "2")]
    author: String,
    #[prost(bytes = "vec", tag = "3")]
    message_id: Vec<u8>,
    #[prost(bytes = "vec", tag = "4")]
    operation_id: Vec<u8>,
    #[prost(string, tag = "5")]
    reactor: String,
    #[prost(bytes = "vec", tag = "6")]
    device: Vec<u8>,
    #[prost(uint64, tag = "7")]
    hlc: u64,
    #[prost(bool, tag = "8")]
    removed: bool,
    #[prost(string, tag = "9")]
    emoji: String,
}

fn bad() -> Error {
    Error::Reply("bad reaction")
}

fn peer(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

impl Reaction {
    fn check(&self) -> Result<(), Error> {
        if !peer(&self.author)
            || !peer(&self.reactor)
            || i64::try_from(self.hlc).is_err()
            || !EMOJI.contains(&self.emoji.as_str())
        {
            return Err(bad());
        }
        Ok(())
    }

    fn wire(&self) -> Wire {
        Wire {
            group_id: self.group_id.to_vec(),
            author: self.author.clone(),
            message_id: self.message_id.to_vec(),
            operation_id: self.operation_id.to_vec(),
            reactor: self.reactor.clone(),
            device: self.device.to_vec(),
            hlc: self.hlc,
            removed: self.removed,
            emoji: self.emoji.clone(),
        }
    }

    pub(super) fn encode_unchecked(&self) -> Vec<u8> {
        self.wire().encode_to_vec()
    }

    /// Encode a validated operation without the outer tag.
    ///
    /// # Errors
    /// Returns an error for invalid identities, HLC or emoji, or an oversized result.
    pub fn encode(&self) -> Result<Vec<u8>, Error> {
        self.check()?;
        let bytes = self.encode_unchecked();
        if bytes.len() > MAX_BYTES {
            return Err(bad());
        }
        Ok(bytes)
    }

    /// Decode bounded canonical protobuf and validate every field.
    ///
    /// # Errors
    /// Returns an error for malformed, oversized, unknown, noncanonical or invalid content.
    pub fn decode(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.is_empty() || bytes.len() > MAX_BYTES {
            return Err(bad());
        }
        let wire = Wire::decode(bytes).map_err(|_| bad())?;
        if wire.encode_to_vec() != bytes {
            return Err(bad());
        }
        let reaction = Self {
            group_id: wire.group_id.try_into().map_err(|_| bad())?,
            author: wire.author,
            message_id: wire.message_id.try_into().map_err(|_| bad())?,
            operation_id: wire.operation_id.try_into().map_err(|_| bad())?,
            reactor: wire.reactor,
            device: wire.device.try_into().map_err(|_| bad())?,
            hlc: wire.hlc,
            removed: wire.removed,
            emoji: wire.emoji,
        };
        reaction.check()?;
        Ok(reaction)
    }
}

#[cfg(test)]
mod tests;
