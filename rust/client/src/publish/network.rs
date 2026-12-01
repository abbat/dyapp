//! Profile storage reads, conditional publication and signed readback health outcomes.
use super::{
    condition, photos, take_photos, Error, Failure, ForeignDraft, Identity, Node, Profile,
    ProfilePublication, ProfilePublicationOutcome, Store,
};
use crate::scores::Scores;
use crate::selection::Operation;
use dyapp_identity::SignedRecord;
use dyapp_p2p_net::proto::Status;
use prost::Message;

pub(super) async fn send_prepared(
    store: &Store,
    node: &mut Node,
    identity: &Identity,
    attempt: &ProfilePublication,
    stay_hidden: bool,
    foreign: ForeignDraft,
    scores: &mut Scores,
) -> Result<ProfilePublicationOutcome, Failure> {
    let mut next = store.profile_publication_record(identity, attempt)?;
    let observed = condition::newest(node, identity, scores).await?;
    if let Some((record, profile)) = observed.as_ref() {
        if let Some(id) = store.matching_dispatch(attempt, &record.encode_to_vec())? {
            let staged = photos::prepare(store, node, identity, profile, scores).await?;
            photos::finish(store, node, identity, staged, profile, scores).await?;
            return Ok(store.reconcile_pending_publication(identity, id, profile)?);
        }
    }
    store.check_pending_publication(identity, attempt)?;
    let held = observed.as_ref().map(|(_, profile)| profile);
    if let Some(held) = condition::foreign_source(store, identity, attempt, held, &next)? {
        if matches!(foreign, ForeignDraft::Import) {
            take_photos(store, node, held, scores).await?;
            store.commit_profile_import(identity, attempt, held)?;
        }
        return Err(Failure::Missed);
    }
    condition::bind(&mut next, observed.as_ref())?;
    let staged = photos::prepare(store, node, identity, &next, scores).await?;
    store.check_pending_publication(identity, attempt)?;
    let signed = next.sign(identity);
    store.record_pending_dispatch(attempt, &signed.encode_to_vec())?;
    let profile = match observed {
        Some((record, _)) if record == signed => next,
        _ => send_signed(node, identity, next, signed, scores)
            .await
            .map_err(condition::publication_error)?,
    };
    photos::finish(store, node, identity, staged, &profile, scores).await?;
    Ok(store.commit_profile_publication(identity, attempt, &profile, stay_hidden)?)
}

// Publish `profile` to `node` and read it back. Refused as stale unless the node holds this same
// profile, from a publish whose reply was lost.
pub(super) async fn send(
    node: &mut Node,
    identity: &Identity,
    profile: Profile,
    scores: &mut Scores,
) -> Result<Profile, Error> {
    let signed = profile.sign(identity);
    send_signed(node, identity, profile, signed, scores).await
}

async fn send_signed(
    node: &mut Node,
    identity: &Identity,
    profile: Profile,
    signed: SignedRecord,
    scores: &mut Scores,
) -> Result<Profile, Error> {
    let peer = node.peer();
    let started = std::time::Instant::now();
    let result = send_inner(node, identity, profile, signed).await;
    match &result {
        Ok(_) => scores.success(peer, Operation::ProfilePublish, started.elapsed()),
        Err(Error::Reply("readback differs from the published profile")) => {
            scores.invalid(peer, Operation::ProfilePublish);
        }
        Err(_) => scores.fault(peer, crate::now(), Operation::ProfilePublish),
    }
    result
}

async fn send_inner(
    node: &mut Node,
    identity: &Identity,
    profile: Profile,
    signed: SignedRecord,
) -> Result<Profile, Error> {
    let peer_id = identity.peer_id();
    let result = if profile.previous.is_some() {
        node.publish_profile_conditional(signed.clone()).await
    } else {
        node.publish_profile(signed.clone()).await
    };
    match result {
        Ok(()) => {}
        Err(Error::Status(Status::Stale))
            if node.get_profile_signed(&peer_id).await?.0 == signed =>
        {
            return Ok(profile);
        }
        Err(error) => return Err(error),
    }
    if node.get_profile_signed(&peer_id).await?.0 != signed {
        return Err(Error::Reply("readback differs from the published profile"));
    }
    Ok(profile)
}
