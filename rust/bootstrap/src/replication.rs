//! Reed-Solomon erasure coding, and the shard layout of media blobs.

use crate::error::{BootstrapError, Result};
use reed_solomon_erasure::galois_8::ReedSolomon;
use serde::{Deserialize, Serialize};

/// One shard of an encoded blob.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplicationFragment {
    /// Index: data shards first, then parity.
    pub shard_id: usize,
    /// Data shards of the encoding.
    pub total_shards: usize,
    /// Parity shards of the encoding.
    pub total_parity: usize,
    /// Shard bytes; the last data shard is zero-padded.
    pub data: Vec<u8>,
}

/// A Reed-Solomon codec of fixed data and parity shard counts.
pub struct Replication {
    data_shards: usize,
    parity_shards: usize,
}

impl Replication {
    /// A codec of `data_shards` and `parity_shards`; fails with no data shards or above 256 in total.
    ///
    /// # Errors
    ///
    /// Returns an error if there are no data shards or the combined shard count exceeds 256.
    pub fn new(data_shards: usize, parity_shards: usize) -> Result<Self> {
        if data_shards == 0
            || data_shards > 256
            || parity_shards > 256usize.saturating_sub(data_shards)
        {
            return Err(BootstrapError::ReplicationError(
                "Too many shards (max 256)".to_string(),
            ));
        }

        Ok(Self {
            data_shards,
            parity_shards,
        })
    }

    /// A codec storing `replication_factor` (1 to 4) times the data at most, rounded up.
    ///
    /// # Errors
    ///
    /// Returns an error if the replication factor is outside 1–4.
    pub fn new_with_replication_factor(replication_factor: usize) -> Result<Self> {
        match replication_factor {
            1 => Self::new(1, 0),
            2 => Self::new(1, 1),
            3 => Self::new(2, 1),
            4 => Self::new(3, 1),
            _ => Err(BootstrapError::ReplicationError(
                "Unsupported replication factor".to_string(),
            )),
        }
    }

    /// Splits `data` into equal data shards and adds the parity shards.
    ///
    /// # Errors
    ///
    /// Returns an error if `data` is empty, the configured shard counts are not accepted by the
    /// Reed–Solomon codec or parity encoding fails.
    pub fn encode(&self, data: &[u8]) -> Result<Vec<ReplicationFragment>> {
        if data.is_empty() {
            return Err(BootstrapError::ReplicationError(
                "Cannot encode empty data".to_string(),
            ));
        }

        let shard_size = data.len().div_ceil(self.data_shards);
        let mut shards: Vec<Vec<u8>> =
            vec![vec![0; shard_size]; self.data_shards.saturating_add(self.parity_shards)];

        for (shard, chunk) in shards.iter_mut().zip(data.chunks(shard_size)) {
            for (target, source) in shard.iter_mut().zip(chunk) {
                *target = *source;
            }
        }

        if self.parity_shards > 0 {
            ReedSolomon::new(self.data_shards, self.parity_shards)
                .and_then(|rs| rs.encode(&mut shards))
                .map_err(|e| BootstrapError::ReplicationError(format!("{e:?}")))?;
        }

        Ok(shards
            .into_iter()
            .enumerate()
            .map(|(id, data)| ReplicationFragment {
                shard_id: id,
                total_shards: self.data_shards,
                total_parity: self.parity_shards,
                data,
            })
            .collect())
    }

    /// Rebuilds the first `original_length` bytes from at least the data shard count of fragments.
    ///
    /// # Errors
    ///
    /// Returns an error if too few fragments are supplied, shard counts or fragment sizes are
    /// invalid, reconstruction fails, a reconstructed data shard is missing, or `original_length`
    /// exceeds the reconstructed data.
    pub fn decode(
        &self,
        fragments: &[ReplicationFragment],
        original_length: usize,
    ) -> Result<Vec<u8>> {
        if fragments.len() < self.data_shards {
            return Err(BootstrapError::ReplicationError(
                "Not enough shards to decode".to_string(),
            ));
        }

        let mut shards: Vec<Option<Vec<u8>>> =
            vec![None; self.data_shards.saturating_add(self.parity_shards)];

        for fragment in fragments {
            if let Some(shard) = shards.get_mut(fragment.shard_id) {
                *shard = Some(fragment.data.clone());
            }
        }

        if self.parity_shards > 0 {
            ReedSolomon::new(self.data_shards, self.parity_shards)
                .and_then(|rs| rs.reconstruct(&mut shards))
                .map_err(|e| BootstrapError::ReplicationError(format!("{e:?}")))?;
        } else {
            let expected = shards.first().and_then(Option::as_ref).map(Vec::len);
            if shards
                .iter()
                .take(self.data_shards)
                .any(|shard| shard.as_ref().map(Vec::len) != expected)
            {
                return Err(BootstrapError::ReplicationError(
                    "Inconsistent shard sizes".to_string(),
                ));
            }
        }

        let available = shards
            .iter()
            .take(self.data_shards)
            .filter_map(Option::as_ref)
            .map(Vec::len)
            .sum::<usize>();
        if original_length > available {
            return Err(BootstrapError::ReplicationError(
                "Original length exceeds reconstructed data".to_string(),
            ));
        }

        let mut result = Vec::with_capacity(original_length);
        for shard in shards.iter().take(self.data_shards) {
            result.extend_from_slice(shard.as_ref().ok_or_else(|| {
                BootstrapError::ReplicationError("Reconstructed shard missing".to_string())
            })?);
        }

        result.truncate(original_length);
        Ok(result)
    }

    /// Stored bytes per data byte, rounded up.
    #[must_use]
    pub fn replication_factor(&self) -> usize {
        self.data_shards
            .saturating_add(self.parity_shards)
            .div_ceil(self.data_shards)
    }

    /// Shards that can be lost: the parity count.
    #[must_use]
    pub fn fault_tolerance(&self) -> usize {
        self.parity_shards
    }
}

/// Largest media object stored whole, and the size of one data shard at most.
pub const MEDIA_OBJECT_BYTES: usize = 1 << 20;
/// Largest media blob.
pub const MEDIA_MAX_BYTES: usize = 6 * MEDIA_OBJECT_BYTES;
/// Parity shards of every sharded media blob.
pub const MEDIA_PARITY: usize = 4;

/// Shard layout of a media manifest, derived from protocol constants.
pub trait MediaManifestExt {
    /// Data shard count, or `None` for a manifest of invalid shape.
    fn data_shards(&self) -> Option<usize>;
    /// Bytes of every shard.
    fn shard_size(&self) -> Option<usize>;
    /// Whether `data` is shard `index`: right size and hash.
    fn accepts(&self, index: usize, data: &[u8]) -> bool;
    /// Bytes charged to the owner's quota: the blob plus its parity.
    fn billed_bytes(&self) -> Option<u64>;
}

impl MediaManifestExt for dyapp_p2p_net::proto::MediaManifest {
    /// Derives the codec from protocol constants, rejecting untrusted shapes before allocation.
    fn data_shards(&self) -> Option<usize> {
        let length = usize::try_from(self.length).ok()?;
        let k = length.div_ceil(MEDIA_OBJECT_BYTES);
        (self.hash.len() == 32
            && (1..=MEDIA_MAX_BYTES).contains(&length)
            && self.shard_hashes.len() == k.saturating_add(MEDIA_PARITY)
            && self.shard_hashes.iter().all(|h| h.len() == 32))
        .then_some(k)
    }

    fn shard_size(&self) -> Option<usize> {
        Some(
            usize::try_from(self.length)
                .ok()?
                .div_ceil(self.data_shards()?),
        )
    }

    fn accepts(&self, index: usize, data: &[u8]) -> bool {
        self.shard_size() == Some(data.len())
            && self
                .shard_hashes
                .get(index)
                .is_some_and(|h| h.as_slice() == dyapp_identity::sha256(data))
    }

    fn billed_bytes(&self) -> Option<u64> {
        let k = self.data_shards()? as u64;
        let shards = k.checked_add(MEDIA_PARITY as u64)?;
        Some(self.length.checked_mul(shards)?.div_ceil(k))
    }
}

/// Returns the unique manifest and bounded fragments of a nonempty protocol-sized blob.
///
/// # Errors
///
/// Returns an error if the blob is empty or larger than 6 MiB, or erasure encoding fails.
pub fn media_encode(data: &[u8]) -> Result<(dyapp_p2p_net::proto::MediaManifest, Vec<Vec<u8>>)> {
    if !(1..=MEDIA_MAX_BYTES).contains(&data.len()) {
        return Err(BootstrapError::ReplicationError(
            "media length outside 1..6 MiB".into(),
        ));
    }
    let k = data.len().div_ceil(MEDIA_OBJECT_BYTES);
    let fragments = Replication::new(k, MEDIA_PARITY)?.encode(data)?;
    let shards: Vec<_> = fragments.into_iter().map(|f| f.data).collect();
    Ok((
        dyapp_p2p_net::proto::MediaManifest {
            hash: dyapp_identity::sha256(data).to_vec(),
            length: data.len() as u64,
            shard_hashes: shards
                .iter()
                .map(|s| dyapp_identity::sha256(s).to_vec())
                .collect(),
        },
        shards,
    ))
}

/// Rebuilds a blob from shards checked against `manifest`; fails on an invalid or duplicate shard.
///
/// # Errors
///
/// Returns an error if the manifest or any shard is invalid, a shard index repeats,
/// reconstruction fails, or the reconstructed blob hash differs from the manifest.
pub fn media_decode(
    manifest: &dyapp_p2p_net::proto::MediaManifest,
    shards: &[(usize, Vec<u8>)],
) -> Result<Vec<u8>> {
    let k = manifest
        .data_shards()
        .ok_or_else(|| BootstrapError::ReplicationError("invalid manifest".into()))?;
    let mut fragments = Vec::new();
    for (index, data) in shards {
        if !manifest.accepts(*index, data)
            || fragments
                .iter()
                .any(|f: &ReplicationFragment| f.shard_id == *index)
        {
            return Err(BootstrapError::ReplicationError(
                "invalid or duplicate shard".into(),
            ));
        }
        fragments.push(ReplicationFragment {
            shard_id: *index,
            total_shards: k,
            total_parity: MEDIA_PARITY,
            data: data.clone(),
        });
    }
    let length = usize::try_from(manifest.length)
        .map_err(|_| BootstrapError::ReplicationError("invalid media length".into()))?;
    let data = Replication::new(k, MEDIA_PARITY)?.decode(&fragments, length)?;
    if dyapp_identity::sha256(&data).as_slice() != manifest.hash {
        return Err(BootstrapError::ReplicationError(
            "decoded media hash mismatch".into(),
        ));
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_layout_boundaries_and_four_lost_shards() {
        for (size, k) in [
            (MEDIA_OBJECT_BYTES, 1),
            (MEDIA_OBJECT_BYTES + 1, 2),
            (MEDIA_MAX_BYTES, 6),
        ] {
            let data: Vec<_> = (0..size).map(|i| u8::try_from(i % 251).unwrap()).collect();
            let (manifest, shards) = media_encode(&data).unwrap();
            assert_eq!(manifest.data_shards(), Some(k));
            assert_eq!(
                manifest.billed_bytes(),
                Some((size as u64 * (k as u64 + 4)).div_ceil(k as u64))
            );
            assert!(shards.iter().all(|s| s.len() <= MEDIA_OBJECT_BYTES));
            let surviving: Vec<_> = shards.into_iter().enumerate().skip(4).collect();
            assert_eq!(media_decode(&manifest, &surviving).unwrap(), data);
            assert!(media_decode(&manifest, &surviving[..k - 1]).is_err());
        }
        assert!(media_encode(&[]).is_err());
        assert!(media_encode(&vec![0; MEDIA_MAX_BYTES + 1]).is_err());
    }

    #[test]
    fn media_rejects_bad_shapes_shards_and_decoded_hashes() {
        let (mut manifest, shards) = media_encode(b"proof").unwrap();
        let mut bad = manifest.clone();
        bad.length = u64::MAX;
        assert_eq!(bad.data_shards(), None);
        assert!(!manifest.accepts(10, &shards[0]));
        let mut altered = shards[0].clone();
        altered[0] ^= 1;
        assert!(media_decode(&manifest, &[(0, altered)]).is_err());
        assert!(
            media_decode(&manifest, &[(0, shards[0].clone()), (0, shards[0].clone())]).is_err()
        );
        manifest.hash[0] ^= 1;
        assert!(media_decode(&manifest, &[(0, shards[0].clone())]).is_err());
    }

    #[test]
    fn shard_counts_and_lengths_stop_at_the_protocol_bounds() {
        assert!(Replication::new(0, 0).is_err());
        assert!(Replication::new(0, 1).is_err());
        assert!(Replication::new(1, 255).is_ok());
        assert!(Replication::new(1, 256).is_err());
        assert!(Replication::new(usize::MAX, 1).is_err());

        let rep = Replication::new_with_replication_factor(1).unwrap();
        assert!(rep.encode(&[]).is_err());
        let fragments = rep.encode(b"x").unwrap();
        assert_eq!(rep.decode(&fragments, 0).unwrap(), b"");
        assert_eq!(rep.decode(&fragments, 1).unwrap(), b"x");
        assert!(rep.decode(&fragments, 2).is_err());

        let rep = Replication::new(2, 0).unwrap();
        let mut fragments = rep.encode(b"xy").unwrap();
        fragments[1].data.clear();
        assert!(rep.decode(&fragments, 1).is_err());
    }

    #[test]
    fn manifests_accept_exactly_the_protocol_shard_count() {
        let (mut manifest, _) = media_encode(b"x").unwrap();
        manifest.shard_hashes.pop();
        assert_eq!(manifest.data_shards(), None);
        manifest.shard_hashes.push(vec![0; 32]);
        assert_eq!(manifest.data_shards(), Some(1));
        manifest.hash.clear();
        assert_eq!(manifest.data_shards(), None);
        manifest.hash = vec![0; 32];
        manifest.shard_hashes.push(vec![0; 32]);
        assert_eq!(manifest.data_shards(), None);
    }

    #[test]
    fn test_replication_creation() {
        let rep = Replication::new(2, 1).unwrap();
        assert_eq!(rep.replication_factor(), 2);
        assert_eq!(rep.fault_tolerance(), 1);
    }

    #[test]
    fn test_replication_from_factor() {
        for (factor, expected) in [(1, (1, 0)), (2, (1, 1)), (3, (2, 1)), (4, (3, 1))] {
            let codec = Replication::new_with_replication_factor(factor).unwrap();
            assert_eq!((codec.data_shards, codec.parity_shards), expected);
        }
        for factor in [0, 5] {
            assert!(Replication::new_with_replication_factor(factor).is_err());
        }
    }

    #[test]
    fn test_encode_and_decode() {
        let rep = Replication::new(2, 1).unwrap();
        let data = b"hello world test data";

        let fragments = rep.encode(data).unwrap();
        assert_eq!(fragments.len(), 3); // 2 data + 1 parity

        let decoded = rep.decode(&fragments, data.len()).unwrap();
        assert_eq!(&decoded, data);
    }

    #[test]
    fn test_decode_with_missing_shard() {
        let rep = Replication::new(2, 1).unwrap();
        let data = b"test";

        let mut fragments = rep.encode(data).unwrap();
        fragments.remove(0); // Remove one shard

        let decoded = rep.decode(&fragments, data.len()).unwrap();
        assert_eq!(&decoded, data);
    }

    #[test]
    fn test_fault_tolerance() {
        let rep2 = Replication::new(2, 1).unwrap();
        assert_eq!(rep2.fault_tolerance(), 1); // Tolerate 1 failure

        let rep3 = Replication::new(3, 2).unwrap();
        assert_eq!(rep3.fault_tolerance(), 2); // Tolerate 2 failures
    }
}
