use super::*;
use crate::{config::NodeConfig, media::MediaStore, service::Peer, storage::BootstrapStore};
use dyapp_identity::{Domain, Identity};
use prost::Message;
#[path = "tests/ancestry.rs"]
mod ancestry;
#[path = "tests/shard_ack.rs"]
mod shard_ack;

fn service() -> (dyapp_test_support::TestDir, Service) {
    let test_dir = dyapp_test_support::test_dir().unwrap();
    let dir = test_dir.path().to_string_lossy().into_owned();
    let mut config = NodeConfig::default();
    config.storage.dir = dir.clone().into();
    config.network.id_pow_bits = 0;
    config.limits.min_free_mb = 0;
    config.limits.requests_per_second = 10_000;
    config.limits.media_requests_per_second = 10_000;
    let mut service = Service::new(BootstrapStore::new(&dir).unwrap(), config).unwrap();
    service.media = Some(MediaStore::open(std::path::Path::new(&dir)).unwrap());
    (test_dir, service)
}

fn assert_ok(response: &proto::MediaResponse) {
    assert_eq!(response.status, i32::from(proto::Status::Ok));
}

fn store_shards(
    service: &Service,
    replica: &proto::MediaReplicaPut,
    shards: &[Vec<u8>],
    indices: impl IntoIterator<Item = usize>,
) {
    for index in indices {
        assert_ok(
            &service
                .store_shard(&proto::MediaShardPut {
                    replica: Some(replica.clone()),
                    index: u32::try_from(index).unwrap(),
                    data: shards[index].clone(),
                })
                .unwrap(),
        );
    }
}

fn shard_bytes(service: &Service, hash: &[u8], index: usize) -> Vec<u8> {
    service
        .media
        .as_ref()
        .unwrap()
        .shard(hash, index)
        .unwrap()
        .unwrap()
}

fn fresh_inventory(origin: &Service, record: &SignedRecord, hash: &[u8], remote: PeerId) -> Repair {
    let mut repair =
        Repair::new(origin, record.clone(), vec![hash.to_vec()], Instant::now()).unwrap();
    for index in repair.keys(0) {
        repair.holder(0, index, Some(remote));
    }
    repair
}

fn proof(hash: Vec<u8>) -> SignedRecord {
    Identity::try_generate().unwrap().sign(
        Domain::MediaKeep,
        proto::MediaKeep {
            hashes: vec![hash],
            version: 1,
            time: crate::clock::Clock::system().timestamp().unsigned_abs(),
        }
        .encode_to_vec(),
    )
}

fn replica(
    record: &SignedRecord,
    data: Vec<u8>,
    manifest: Option<proto::MediaManifest>,
) -> proto::MediaReplicaPut {
    proto::MediaReplicaPut {
        data,
        manifest,
        authorization: Some(proto::media_replica_put::Authorization::Keep(
            record.clone(),
        )),
    }
}

fn keep(service: &Service, record: &SignedRecord) {
    let peer = Peer {
        id: "repair-test".into(),
        group: "loopback".into(),
        coarse: "loopback".into(),
    };
    assert_eq!(
        service
            .media(
                &peer,
                proto::MediaRequest {
                    request: Some(proto::media_request::Request::Keep(record.clone())),
                }
            )
            .unwrap()
            .status,
        i32::from(proto::Status::Ok)
    );
}

fn drive(
    repair: &mut Repair,
    origin: &Service,
    me: PeerId,
    nodes: &HashMap<PeerId, &Service>,
    fail_get: bool,
) -> Vec<proto::media_request::Request> {
    let mut requests = Vec::new();
    let mut failed = false;
    for _ in 0..32 {
        repair.advance(origin, me);
        if repair.done() {
            return requests;
        }
        let queued = repair.queued();
        assert!(!queued.is_empty(), "repair stuck");
        for (to, job) in queued {
            let (request, reply) = repair.request(job, origin).unwrap();
            let service = nodes[&to];
            let mut response = match request.request.as_ref().unwrap() {
                proto::media_request::Request::Have(have) => {
                    service.media_inventory(&have.items).unwrap()
                }
                proto::media_request::Request::ReplicaPut(put) => service.store_media(put).unwrap(),
                proto::media_request::Request::ShardPut(put) => service.store_shard(put).unwrap(),
                _ => service
                    .media(
                        &Peer {
                            id: "repair-transfer".into(),
                            group: "loopback".into(),
                            coarse: "loopback".into(),
                        },
                        request.clone(),
                    )
                    .unwrap(),
            };
            // The reply budget is the response cap plus 1 KiB of framing.
            assert!(response.encoded_len() as u64 <= reply);
            let expected = match request.request.as_ref().unwrap() {
                proto::media_request::Request::Have(have) => have.items.len() * 512 + 1024,
                proto::media_request::Request::Get(_) => MEDIA_OBJECT_BYTES + 1024,
                proto::media_request::Request::ShardGet(_) => response.data.len() + 1024,
                _ => usize::try_from(reply).unwrap(),
            };
            assert_eq!(reply, expected as u64);
            let fail = fail_get
                && !failed
                && matches!(request.request, Some(proto::media_request::Request::Get(_)));
            if fail {
                failed = true;
                response.data[0] ^= 1;
            }
            requests.push(request.request.unwrap());
            repair.response(job, Some(response));
            assert!(!repair.has_job(job));
        }
    }
    panic!("repair did not finish");
}

#[test]
fn locally_refused_repair_write_releases_the_job_and_preserves_recoverability() {
    let (_origin_test_dir, origin) = service();
    let (_target_test_dir, target) = service();
    let (me, remote) = (PeerId::random(), PeerId::random());
    let data = b"capped repair".to_vec();
    let hash = dyapp_identity::sha256(&data).to_vec();
    let record = proof(hash.clone());
    origin.store_media(&replica(&record, data, None)).unwrap();
    let mut repair = Repair::new(&origin, record, vec![hash.clone()], Instant::now()).unwrap();
    for index in repair.keys(0) {
        repair.holder(0, index, Some(remote));
    }
    repair.advance(&origin, me);
    for (to, job) in repair.queued() {
        assert_eq!(to, remote);
        let (request, _) = repair.request(job, &origin).unwrap();
        let Some(proto::media_request::Request::Have(have)) = request.request else {
            panic!("expected inventory");
        };
        repair.response(job, Some(target.media_inventory(&have.items).unwrap()));
    }
    repair.advance(&origin, me);
    let writes = repair.queued();
    assert_eq!(writes.len(), 1);
    let (_, job) = writes[0];
    assert!(matches!(
        repair.request(job, &origin).unwrap().0.request,
        Some(proto::media_request::Request::ReplicaPut(_))
    ));
    // The node uses None for a local cap refusal, without a network failure callback.
    repair.response(job, None);
    assert!(!repair.has_job(job));
    repair.advance(&origin, me);
    assert!(repair.done());
    assert_eq!(repair.queued(), [] as [(libp2p::PeerId, usize); 0]);
    assert_eq!(
        repair.results().collect::<Vec<_>>(),
        vec![(hash.as_slice(), false)]
    );
    assert_eq!(target.media.as_ref().unwrap().get(&hash).unwrap(), None);
}

#[test]
fn whole_copy_repair_batches_by_holder_and_only_writes_the_gap() {
    let (_origin_test_dir, origin) = service();
    let (_target_test_dir, target) = service();
    let (me, remote) = (PeerId::random(), PeerId::random());
    let data = b"whole repair".to_vec();
    let hash = dyapp_identity::sha256(&data).to_vec();
    let record = proof(hash.clone());
    assert_ok(
        &origin
            .store_media(&replica(&record, data.clone(), None))
            .unwrap(),
    );
    let mut repair = Repair::new(&origin, record, vec![hash.clone()], Instant::now()).unwrap();
    for index in repair.keys(0) {
        repair.holder(0, index, Some(if index == 1 { remote } else { me }));
    }
    assert_eq!(repair.groups.len(), 2);
    assert!(repair.groups.values().all(|items| items.len() == 1));
    let nodes = HashMap::from([(me, &origin), (remote, &target)]);
    let requests = drive(&mut repair, &origin, me, &nodes, false);
    assert_eq!(
        requests
            .iter()
            .filter(|r| matches!(r, proto::media_request::Request::Have(_)))
            .count(),
        2
    );
    assert_eq!(
        requests
            .iter()
            .filter(|r| matches!(r, proto::media_request::Request::ReplicaPut(_)))
            .count(),
        1
    );
    assert!(!requests.iter().any(|r| matches!(
        r,
        proto::media_request::Request::Get(_) | proto::media_request::Request::ShardGet(_)
    )));
    assert_eq!(
        target.media.as_ref().unwrap().get(&hash).unwrap(),
        Some(data)
    );
    assert_eq!(
        repair.results().collect::<Vec<_>>(),
        vec![(hash.as_slice(), false)]
    );
    repair.response(999, None);
    assert!(repair.request(999, &origin).is_none());
}

#[test]
fn first_shard_only_key_does_not_request_whole_copy_inventory() {
    let (_test_dir, origin) = service();
    let hash = vec![7; 32];
    let record = proof(hash.clone());
    keep(&origin, &record);
    let mut repair = Repair::new(&origin, record, vec![hash.clone()], Instant::now()).unwrap();
    let both = PeerId::random();
    let shard_only = PeerId::random();

    repair.holder(0, REPLICAS - 1, Some(both));
    repair.holder(0, REPLICAS, Some(shard_only));

    assert_eq!(
        repair.groups[&both]
            .iter()
            .map(|part| part.index)
            .collect::<Vec<_>>(),
        vec![None, Some(u32::from(REPLICAS - 1))]
    );
    assert_eq!(
        repair.groups[&shard_only],
        vec![proto::MediaPart {
            hash,
            index: Some(u32::from(REPLICAS)),
        }]
    );
}

#[test]
fn unknown_layout_is_discovered_and_only_the_missing_shard_is_rebuilt() {
    let (_origin_test_dir, origin) = service();
    let (_source_test_dir, source) = service();
    let (_target_test_dir, target) = service();
    let (me, from, to) = (PeerId::random(), PeerId::random(), PeerId::random());
    let data = vec![7; MEDIA_OBJECT_BYTES + 1];
    let (manifest, shards) = media_encode(&data).unwrap();
    let hash = manifest.hash.clone();
    let record = proof(hash.clone());
    keep(&origin, &record);
    let replica = replica(&record, Vec::new(), Some(manifest.clone()));
    store_shards(&source, &replica, &shards, 0..shards.len());
    store_shards(
        &target,
        &replica,
        &shards,
        (0..shards.len()).filter(|&index| index != 1),
    );
    let mut repair = Repair::new(&origin, record, vec![hash.clone()], Instant::now()).unwrap();
    assert_eq!(repair.keys(0).len(), 10);
    for index in repair.keys(0) {
        repair.holder(0, index, Some(if index == 1 { to } else { from }));
    }
    let nodes = HashMap::from([(from, &source), (to, &target)]);
    let requests = drive(&mut repair, &origin, me, &nodes, false);
    let puts = requests
        .iter()
        .filter_map(|r| match r {
            proto::media_request::Request::ShardPut(p) => Some(p.index),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(puts, vec![1]);
    assert!(requests
        .iter()
        .any(|r| matches!(r, proto::media_request::Request::ShardGet(_))));
    assert!(!requests
        .iter()
        .any(|r| matches!(r, proto::media_request::Request::ReplicaPut(_))));
    let stored = shard_bytes(&target, &hash, 1);
    assert_eq!(
        dyapp_identity::sha256(&stored),
        dyapp_identity::sha256(&shards[1])
    );
    assert_eq!(
        repair.results().collect::<Vec<_>>(),
        vec![(hash.as_slice(), false)]
    );
}

#[test]
fn missing_or_invalid_inventory_reports_a_blob_for_reupload() {
    let (_origin_test_dir, origin) = service();
    let (me, remote) = (PeerId::random(), PeerId::random());
    let hash = vec![8; 32];
    let record = proof(hash.clone());
    keep(&origin, &record);
    let mut repair = Repair::new(&origin, record, vec![hash.clone()], Instant::now()).unwrap();
    for index in repair.keys(0) {
        repair.holder(0, index, Some(remote));
    }
    repair.advance(&origin, me);
    let (_, job) = repair.queued().pop().unwrap();
    repair.response(
        job,
        Some(proto::MediaResponse {
            status: proto::Status::Ok.into(),
            inventory: Some(proto::MediaInventory {
                present: vec![proto::MediaPart {
                    hash: vec![9; 32],
                    index: None,
                }],
                ..Default::default()
            }),
            ..Default::default()
        }),
    );
    repair.advance(&origin, me);
    assert!(repair.done());
    assert_eq!(
        repair.results().collect::<Vec<_>>(),
        vec![(hash.as_slice(), true)]
    );
    let mut repair = Repair::new(
        &origin,
        proof(hash.clone()),
        vec![hash.clone()],
        Instant::now(),
    )
    .unwrap();
    for index in repair.keys(0) {
        repair.holder(0, index, None);
    }
    repair.advance(&origin, me);
    assert!(repair.done());
    assert!(repair.results().next().unwrap().1);
}

#[test]
fn an_inventory_is_ignored_unless_every_entry_was_requested_and_bounded() {
    let (_origin_test_dir, origin) = service();
    let remote = PeerId::random();
    let (manifest, _) = media_encode(&vec![7; MEDIA_OBJECT_BYTES + 1]).unwrap();
    let hash = manifest.hash.clone();
    let record = proof(hash.clone());
    keep(&origin, &record);
    let fresh = || fresh_inventory(&origin, &record, &hash, remote);
    let part = |hash: &[u8], index| proto::MediaPart {
        hash: hash.to_vec(),
        index,
    };
    let gap = || vec![part(&hash, None)];
    let other = vec![9; 32];
    let foreign = proto::MediaManifest {
        hash: other.clone(),
        ..manifest.clone()
    };
    assert!(foreign.data_shards().is_some());
    let accepted = |inventory: &proto::MediaInventory| {
        let mut repair = fresh();
        repair.inventory(remote, inventory);
        !repair.blobs[0].gaps.is_empty()
    };
    let inventory = |missing, whole, manifests| proto::MediaInventory {
        missing,
        whole,
        manifests,
        ..Default::default()
    };
    // A full window of whole copies and manifests is accepted; one more is not.
    assert!(accepted(&inventory(
        gap(),
        vec![hash.clone(); WINDOW],
        vec![manifest.clone(); WINDOW]
    )));
    assert!(!accepted(&inventory(
        gap(),
        vec![hash.clone(); WINDOW + 1],
        Vec::new()
    )));
    assert!(!accepted(&inventory(
        gap(),
        Vec::new(),
        vec![manifest.clone(); WINDOW + 1]
    )));
    // Any part, whole copy or manifest for an unrequested hash discards it all.
    let mut missing = gap();
    missing.push(part(&other, None));
    assert!(!accepted(&inventory(missing, Vec::new(), Vec::new())));
    assert!(!accepted(&inventory(gap(), vec![other], Vec::new())));
    assert!(!accepted(&inventory(gap(), Vec::new(), vec![foreign])));
}

#[test]
fn shard_sources_count_only_under_the_adopted_manifest() {
    let (_origin_test_dir, origin) = service();
    let remote = PeerId::random();
    let (manifest, _) = media_encode(&vec![7; MEDIA_OBJECT_BYTES + 1]).unwrap();
    let hash = manifest.hash.clone();
    let record = proof(hash.clone());
    keep(&origin, &record);
    let mut repair = fresh_inventory(&origin, &record, &hash, remote);
    let part = |hash: &[u8], index| proto::MediaPart {
        hash: hash.to_vec(),
        index,
    };
    repair.inventory(
        remote,
        &proto::MediaInventory {
            manifests: vec![manifest.clone()],
            ..Default::default()
        },
    );
    let mut changed = manifest.clone();
    changed.shard_hashes[0] = vec![1; 32];
    let present = |manifest, index| proto::MediaInventory {
        present: vec![part(&hash, Some(index))],
        manifests: vec![manifest],
        ..Default::default()
    };
    repair.inventory(remote, &present(changed, 0));
    assert!(repair.blobs[0].shard_sources.is_empty());
    // Requested, since keys cover ten shards before the layout is known.
    let out_of_range = u32::try_from(manifest.shard_hashes.len()).unwrap();
    repair.inventory(remote, &present(manifest.clone(), out_of_range));
    assert!(repair.blobs[0].shard_sources.is_empty());
    repair.inventory(remote, &present(manifest, 0));
    assert_eq!(repair.blobs[0].shard_sources[&0], [remote]);
}

#[test]
fn local_copies_count_only_when_they_verify() {
    let me = PeerId::random();
    let missing = |origin: &Service, record: &SignedRecord, hash: &[u8]| {
        let mut repair =
            Repair::new(origin, record.clone(), vec![hash.to_vec()], Instant::now()).unwrap();
        for index in repair.keys(0) {
            repair.holder(0, index, None);
        }
        repair.advance(origin, me);
        assert!(repair.done());
        let missing = repair.results().next().unwrap().1;
        missing
    };
    // A whole copy whose bytes no longer match its hash is not a source.
    let (_origin_test_dir, origin) = service();
    let data = b"rotting".to_vec();
    let hash = dyapp_identity::sha256(&data).to_vec();
    let record = proof(hash.clone());
    origin
        .store_media(&replica(&record, data.clone(), None))
        .unwrap();
    assert!(!missing(&origin, &record, &hash));
    let path = origin.media.as_ref().unwrap().path(&hash);
    std::fs::write(&path, b"rotten!").unwrap();
    assert!(missing(&origin, &record, &hash));
    std::fs::write(&path, vec![0; crate::replication::MEDIA_MAX_BYTES + 1]).unwrap();
    assert!(Repair::new(&origin, record.clone(), vec![hash], Instant::now()).is_err());

    // Enough verified local shards make a sharded blob recoverable without peers.
    let (_origin_test_dir, origin) = service();
    let (manifest, shards) = media_encode(&vec![7; MEDIA_OBJECT_BYTES + 1]).unwrap();
    let hash = manifest.hash.clone();
    let record = proof(hash.clone());
    keep(&origin, &record);
    let replica = replica(&record, Vec::new(), Some(manifest));
    for (index, data) in shards.into_iter().enumerate() {
        let put = proto::MediaShardPut {
            replica: Some(replica.clone()),
            index: u32::try_from(index).unwrap(),
            data,
        };
        assert_eq!(
            origin.store_shard(&put).unwrap().status,
            i32::from(proto::Status::Ok)
        );
    }
    assert!(!missing(&origin, &record, &hash));
}

#[test]
fn a_whole_copy_listed_by_this_node_falls_through_to_the_next_source() {
    let (_origin_test_dir, origin) = service();
    let (me, other, lacking) = (PeerId::random(), PeerId::random(), PeerId::random());
    let hash = vec![8; 32];
    let record = proof(hash.clone());
    keep(&origin, &record);
    let mut repair = Repair::new(&origin, record, vec![hash.clone()], Instant::now()).unwrap();
    for index in repair.keys(0) {
        for peer in [other, me, lacking] {
            repair.holder(0, index, Some(peer));
        }
    }
    repair.inventoried = true;
    repair.inventory(
        lacking,
        &proto::MediaInventory {
            missing: vec![proto::MediaPart {
                hash: hash.clone(),
                index: None,
            }],
            ..Default::default()
        },
    );
    // Sources are tried last-in first, so this node's own listing comes up first.
    for peer in [other, me] {
        repair.inventory(
            peer,
            &proto::MediaInventory {
                whole: vec![hash.clone()],
                ..Default::default()
            },
        );
    }
    repair.advance(&origin, me);
    let queued = repair.queued();
    assert_eq!(queued.len(), 1);
    assert_eq!(queued[0].0, other);
    assert!(matches!(
        repair.request(queued[0].1, &origin).unwrap().0.request,
        Some(proto::media_request::Request::Get(_))
    ));
}

#[test]
fn a_bad_source_is_retried_and_fetches_are_hash_checked() {
    let (_origin_test_dir, origin) = service();
    let (_source_test_dir, source) = service();
    let (_second_test_dir, second) = service();
    let (_target_test_dir, target) = service();
    let (me, a, b, to) = (
        PeerId::random(),
        PeerId::random(),
        PeerId::random(),
        PeerId::random(),
    );
    let data = b"retry repair".to_vec();
    let hash = dyapp_identity::sha256(&data).to_vec();
    let record = proof(hash.clone());
    keep(&origin, &record);
    for s in [&source, &second] {
        s.store_media(&replica(&record, data.clone(), None))
            .unwrap();
    }
    let mut repair = Repair::new(&origin, record, vec![hash.clone()], Instant::now()).unwrap();
    for index in repair.keys(0) {
        repair.holder(
            0,
            index,
            Some(match index {
                0 => to,
                1 => a,
                _ => b,
            }),
        );
    }
    let requests = drive(
        &mut repair,
        &origin,
        me,
        &HashMap::from([(a, &source), (b, &second), (to, &target)]),
        true,
    );
    assert_eq!(
        requests
            .iter()
            .filter(|r| matches!(r, proto::media_request::Request::Get(_)))
            .count(),
        2
    );
    assert_eq!(
        target.media.as_ref().unwrap().get(&hash).unwrap(),
        Some(data)
    );
    assert!(!repair.results().next().unwrap().1);
    assert!(repair.transferred());
}

#[test]
fn a_manifest_with_fewer_than_k_shards_and_a_bad_decode_are_missing() {
    let (_origin_test_dir, origin) = service();
    let (_source_test_dir, source) = service();
    let (_target_test_dir, target) = service();
    let (me, from, to) = (PeerId::random(), PeerId::random(), PeerId::random());
    let (mut manifest, shards) = media_encode(&vec![3; MEDIA_OBJECT_BYTES + 1]).unwrap();
    manifest.hash[0] ^= 1;
    let hash = manifest.hash.clone();
    let record = proof(hash.clone());
    let replica = replica(&record, Vec::new(), Some(manifest));
    origin.store_media(&replica).unwrap();
    store_shards(&source, &replica, &shards, [0]);
    let run = |origin: &Service| {
        let mut repair =
            Repair::new(origin, record.clone(), vec![hash.clone()], Instant::now()).unwrap();
        for index in repair.keys(0) {
            repair.holder(0, index, Some(if index == 1 { to } else { from }));
        }
        let requests = drive(
            &mut repair,
            origin,
            me,
            &HashMap::from([(from, &source), (to, &target)]),
            false,
        );
        assert!(repair.results().next().unwrap().1);
        assert!(!requests.iter().any(|r| matches!(
            r,
            proto::media_request::Request::ReplicaPut(_)
                | proto::media_request::Request::ShardPut(_)
        )));
    };
    run(&origin);
    store_shards(&source, &replica, &shards, [2]);
    run(&origin);
    assert!(origin
        .media
        .as_ref()
        .unwrap()
        .manifest(&hash)
        .unwrap()
        .is_none());
}
