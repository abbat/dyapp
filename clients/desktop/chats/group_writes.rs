use std::path::Path;
use std::sync::Mutex;

use crate::profile;
use crate::search::ProfileCache;
use dyapp_client::chat;
use dyapp_client::session::Session;
use dyapp_client::session::{GroupInvite, GroupJoinRequest};
use dyapp_identity::network::{self, Settings};
use dyapp_identity::Identity;
use dyapp_profile::VerifiedProfile;

struct GroupContext<'a> {
    cache: &'a Mutex<ProfileCache>,
    root: &'a Path,
    dir: &'a Path,
    identity: &'a Identity,
    device_key: &'a Identity,
}

impl<'a> GroupContext<'a> {
    fn new(
        cache: &'a Mutex<ProfileCache>,
        root: &'a Path,
        dir: &'a Path,
        identity: &'a Identity,
        device_key: &'a Identity,
    ) -> Self {
        Self {
            cache,
            root,
            dir,
            identity,
            device_key,
        }
    }
}

struct GroupOperation {
    session: Session,
    node: dyapp_client::Node,
    seal_key: zeroize::Zeroizing<[u8; 32]>,
    profiles: Vec<VerifiedProfile>,
}

async fn submit(
    operation: &mut GroupOperation,
    writes: Vec<dyapp_client::PreparedEnvelope>,
) -> Result<(), String> {
    operation
        .session
        .submit_group_writes(
            std::slice::from_mut(&mut operation.node),
            writes,
            &operation.seal_key,
        )
        .await
        .map_err(|error| error.to_string())
}

async fn open_operation(
    context: GroupContext<'_>,
    peers: Vec<String>,
) -> Result<GroupOperation, String> {
    let store = super::super::open(context.dir, context.identity)?;
    let own = profile::stored(&store)?;
    if own.version == 0 {
        return Err("ownUnpublished".into());
    }
    let own =
        dyapp_profile::verify(&own.sign(context.identity)).map_err(|error| error.to_string())?;
    let epoch = context
        .cache
        .lock()
        .map_err(|error| error.to_string())?
        .bind(context.dir)?;
    let active = network::load(context.dir, Settings::Active)
        .map_err(|error| error.to_string())?
        .ok_or("notConnected")?;
    let mut node = profile::connect_at(context.dir, &active).await?;
    let mut profiles = Vec::with_capacity(peers.len() + 1);
    profiles.push(own.clone());
    for peer in peers {
        let fetched = node
            .get_profile(&peer)
            .await
            .map_err(|error| error.to_string())?;
        profiles.push(super::super::accept_peer(
            context.cache,
            epoch,
            &peer,
            fetched,
        )?);
    }
    let seal_key = crate::sealing_key(context.root, context.dir, &store)?;
    let session = super::super::shared_session(
        store,
        context.identity,
        context.device_key,
        &seal_key,
        context.dir,
    )?;
    if !own
        .profile
        .devices
        .contains(&session.certificate().map_err(|error| error.to_string())?)
    {
        return Err("deviceUnlisted".into());
    }
    Ok(GroupOperation {
        session,
        node,
        seal_key,
        profiles,
    })
}

fn group_peers(
    dir: &Path,
    identity: &Identity,
    group_id: &[u8],
    additional: Option<&str>,
) -> Result<Vec<String>, String> {
    let mut peers = super::read_group_members(dir, identity, group_id)?
        .into_iter()
        .map(|member| member.peer_id)
        .collect::<Vec<_>>();
    if let Some(peer) = additional {
        if !peers.iter().any(|current| current == peer) {
            peers.push(peer.to_owned());
        }
    }
    Ok(peers)
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GroupCreationView {
    pub group_id: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GroupInviteView {
    pub group_id: Vec<u8>,
    pub link: String,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GroupJoinRequestView {
    pub group_id: Vec<u8>,
    pub requester: String,
    pub request_id: Vec<u8>,
}

async fn create_group(
    context: GroupContext<'_>,
    name: &str,
    description: &str,
    members: Vec<String>,
) -> Result<GroupCreationView, String> {
    let mut operation = open_operation(context, members).await?;
    let own_mailbox =
        chat::device_mailbox(&operation.session.certificate().map_err(|e| e.to_string())?)
            .map_err(|error| error.to_string())?;
    let packages = chat::key_packages(&mut operation.node, &own_mailbox, &operation.profiles)
        .await
        .map_err(|error| error.to_string())?;
    let (group_id, writes) = operation
        .session
        .create_group(
            name,
            description,
            &packages,
            &operation.profiles,
            &operation.seal_key,
        )
        .map_err(|error| error.to_string())?;
    submit(&mut operation, writes).await?;
    Ok(GroupCreationView { group_id })
}

async fn join_group(context: GroupContext<'_>, link: &str) -> Result<Vec<u8>, String> {
    let invite = decode_invite(link)?;
    let mut operation = open_operation(context, vec![invite.creator.clone()]).await?;
    let request_id = request_id()?;
    let device: [u8; 32] =
        chat::device_mailbox(&operation.session.certificate().map_err(|e| e.to_string())?)
            .map_err(|error| error.to_string())?
            .try_into()
            .map_err(|_| "deviceMailbox")?;
    let requester = operation.session.store().owner_peer_id().to_owned();
    let writes = operation
        .session
        .prepare_group_join_request(
            &invite,
            &requester,
            device,
            request_id,
            &operation.profiles,
            &operation.seal_key,
        )
        .map_err(|error| error.to_string())?;
    submit(&mut operation, writes).await?;
    Ok(request_id.to_vec())
}

async fn add_group_member(
    context: GroupContext<'_>,
    group_id: &[u8],
    peer_id: &str,
) -> Result<(), String> {
    super::check_group_id(group_id)?;
    let peers = group_peers(context.dir, context.identity, group_id, Some(peer_id))?;
    let mut operation = open_operation(context, peers).await?;
    let target = operation
        .profiles
        .iter()
        .find(|profile| profile.peer_id == peer_id)
        .ok_or("unknownPeer")?
        .clone();
    let packages = chat::key_packages(&mut operation.node, &[], &[target])
        .await
        .map_err(|error| error.to_string())?;
    let writes = operation
        .session
        .add_group_member(
            group_id,
            &packages,
            &operation.profiles,
            &operation.seal_key,
        )
        .map_err(|error| error.to_string())?;
    submit(&mut operation, writes).await
}

async fn remove_group_member(
    context: GroupContext<'_>,
    group_id: &[u8],
    target: &str,
) -> Result<(), String> {
    super::check_group_id(group_id)?;
    let peers = group_peers(context.dir, context.identity, group_id, Some(target))?;
    let mut operation = open_operation(context, peers).await?;
    let writes = operation
        .session
        .remove_group_member(group_id, target, &operation.profiles, &operation.seal_key)
        .map_err(|error| error.to_string())?;
    submit(&mut operation, writes).await
}

async fn ban_group_member(
    context: GroupContext<'_>,
    group_id: &[u8],
    target: &str,
) -> Result<(), String> {
    super::check_group_id(group_id)?;
    let peers = group_peers(context.dir, context.identity, group_id, Some(target))?;
    let mut operation = open_operation(context, peers).await?;
    let writes = operation
        .session
        .ban_group_member(group_id, target, &operation.profiles, &operation.seal_key)
        .map_err(|error| error.to_string())?;
    submit(&mut operation, writes).await
}

async fn set_group_member_role(
    context: GroupContext<'_>,
    group_id: &[u8],
    target: &str,
    role: &str,
) -> Result<(), String> {
    super::check_group_id(group_id)?;
    let role = match role {
        "admin" => dyapp_messaging::mls::GroupRole::Admin,
        "member" => dyapp_messaging::mls::GroupRole::Member,
        _ => return Err("role".into()),
    };
    let peers = group_peers(context.dir, context.identity, group_id, Some(target))?;
    let mut operation = open_operation(context, peers).await?;
    let writes = operation
        .session
        .set_group_member_role(group_id, target, role, &operation.seal_key)
        .map_err(|error| error.to_string())?;
    submit(&mut operation, writes).await
}

async fn create_group_invite(
    context: GroupContext<'_>,
    group_id: &[u8],
    expires_at_ms: Option<i64>,
    max_uses: Option<u32>,
    approval: bool,
) -> Result<GroupInviteView, String> {
    super::check_group_id(group_id)?;
    let peers = group_peers(context.dir, context.identity, group_id, None)?;
    let mut operation = open_operation(context, peers).await?;
    let invite = operation
        .session
        .create_group_invite(
            group_id,
            expires_at_ms,
            max_uses,
            approval,
            &operation.seal_key,
        )
        .map_err(|error| error.to_string())?;
    Ok(GroupInviteView {
        group_id: invite.group_id.clone(),
        link: encode_invite(&invite),
    })
}

async fn approve_group_join_request(
    context: GroupContext<'_>,
    group_id: &[u8],
    requester: &str,
    request_id: &[u8],
) -> Result<(), String> {
    super::check_group_id(group_id)?;
    let peers = group_peers(context.dir, context.identity, group_id, Some(requester))?;
    let mut operation = open_operation(context, peers).await?;
    let pending = operation
        .session
        .pending_group_join_requests()
        .map_err(|error| error.to_string())?;
    let request = pending
        .iter()
        .find(|request| {
            request.group_id == group_id
                && request.requester == requester
                && request.request_id.as_slice() == request_id
        })
        .ok_or("unknownJoinRequest")?;
    let target = operation
        .profiles
        .iter()
        .find(|profile| profile.peer_id == requester)
        .ok_or("unknownPeer")?
        .clone();
    let packages = chat::key_packages(&mut operation.node, &[], &[target])
        .await
        .map_err(|error| error.to_string())?;
    let writes = operation
        .session
        .approve_group_join_request(request, &packages, &operation.profiles, &operation.seal_key)
        .map_err(|error| error.to_string())?;
    submit(&mut operation, writes).await
}

fn pending_group_invites(
    dir: &Path,
    identity: &Identity,
) -> Result<Vec<GroupJoinRequestView>, String> {
    let requests = super::super::open(dir, identity)?
        .pending_group_join_requests()
        .map_err(|error| error.to_string())?;
    requests
        .into_iter()
        .map(|(group_id, bytes)| {
            let request = GroupJoinRequest::decode(&bytes).map_err(|error| error.to_string())?;
            if request.group_id != group_id {
                return Err("joinRequest".into());
            }
            Ok(GroupJoinRequestView {
                group_id,
                requester: request.requester,
                request_id: request.request_id.to_vec(),
            })
        })
        .collect()
}

fn request_id() -> Result<[u8; 16], String> {
    Identity::try_generate()
        .map_err(|error| error.to_string())?
        .public_key()[..16]
        .try_into()
        .map_err(|_| "requestId".into())
}

fn encode_invite(invite: &GroupInvite) -> String {
    let hex = |bytes: &[u8]| dyapp_identity::hex(bytes);
    let i64_text = |value: Option<i64>| value.map_or_else(|| "-".into(), |v| v.to_string());
    let u32_text = |value: Option<u32>| value.map_or_else(|| "-".into(), |v| v.to_string());
    format!(
        "dyapp/group-invite/v1?group={}&link={}&secret={}&creator={}&epoch={}&expires={}&maxUses={}&approval={}",
        hex(&invite.group_id),
        hex(&invite.link_id),
        hex(&invite.secret),
        invite.creator,
        invite.created_epoch,
        i64_text(invite.expires_at_ms),
        u32_text(invite.max_uses),
        u8::from(invite.approval),
    )
}

fn decode_hex<const N: usize>(value: &str) -> Result<[u8; N], String> {
    if value.len() != N * 2 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("invite".into());
    }
    let mut result = [0; N];
    for (index, byte) in result.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&value[index * 2..index * 2 + 2], 16).map_err(|_| "invite")?;
    }
    Ok(result)
}

fn decode_invite(value: &str) -> Result<GroupInvite, String> {
    let mut fields = value.split('&');
    let group = fields.next().ok_or("invite")?;
    let group_id: [u8; 32] = decode_hex(
        group
            .strip_prefix("dyapp/group-invite/v1?group=")
            .ok_or("invite")?,
    )?;
    let link_id = decode_hex(
        fields
            .next()
            .ok_or("invite")?
            .strip_prefix("link=")
            .ok_or("invite")?,
    )?;
    let secret = decode_hex(
        fields
            .next()
            .ok_or("invite")?
            .strip_prefix("secret=")
            .ok_or("invite")?,
    )?;
    let creator = fields
        .next()
        .ok_or("invite")?
        .strip_prefix("creator=")
        .ok_or("invite")?;
    if creator.len() != 64 || !creator.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("invite".into());
    }
    let created_epoch = fields
        .next()
        .ok_or("invite")?
        .strip_prefix("epoch=")
        .ok_or("invite")?
        .parse()
        .map_err(|_| "invite")?;
    let expires_at_ms = decode_optional_i64(
        fields
            .next()
            .ok_or("invite")?
            .strip_prefix("expires=")
            .ok_or("invite")?,
    )?;
    let max_uses = decode_optional_u32(
        fields
            .next()
            .ok_or("invite")?
            .strip_prefix("maxUses=")
            .ok_or("invite")?,
    )?;
    let approval = match fields
        .next()
        .ok_or("invite")?
        .strip_prefix("approval=")
        .ok_or("invite")?
    {
        "0" => false,
        "1" => true,
        _ => return Err("invite".into()),
    };
    if fields.next().is_some() {
        return Err("invite".into());
    }
    Ok(GroupInvite {
        group_id: group_id.to_vec(),
        link_id,
        creator: creator.to_owned(),
        secret,
        created_epoch,
        expires_at_ms,
        max_uses,
        approval,
    })
}

fn decode_optional_i64(value: &str) -> Result<Option<i64>, String> {
    if value == "-" {
        Ok(None)
    } else {
        value.parse().map(Some).map_err(|_| "invite".into())
    }
}

fn decode_optional_u32(value: &str) -> Result<Option<u32>, String> {
    if value == "-" {
        Ok(None)
    } else {
        value.parse().map(Some).map_err(|_| "invite".into())
    }
}

pub(crate) mod commands {
    use super::GroupContext;
    use crate::search::SearchState;
    use std::sync::Arc;

    #[tauri::command]
    pub(crate) async fn create_group(
        app: tauri::AppHandle,
        state: tauri::State<'_, crate::IdentityState>,
        searching: tauri::State<'_, SearchState>,
        sessions: tauri::State<'_, crate::chats::Sessions>,
        name: String,
        description: String,
        members: Vec<String>,
    ) -> Result<super::GroupCreationView, String> {
        let lease = state.lease()?;
        let (identity, dir) = lease.active().clone();
        let root = crate::config_dir(&app)?;
        let cache = Arc::clone(&searching.0);
        let sessions = Arc::clone(&sessions.0);
        tauri::async_runtime::spawn_blocking(move || {
            let _lease = lease;
            let _session = sessions.lock().map_err(|e| e.to_string())?;
            let device = crate::device_key(&root, &dir, &identity)?;
            tauri::async_runtime::block_on(super::create_group(
                GroupContext::new(&cache, &root, &dir, &identity, &device),
                &name,
                &description,
                members,
            ))
        })
        .await
        .map_err(|e| e.to_string())?
    }

    #[tauri::command]
    pub(crate) async fn join_group(
        app: tauri::AppHandle,
        state: tauri::State<'_, crate::IdentityState>,
        searching: tauri::State<'_, SearchState>,
        sessions: tauri::State<'_, crate::chats::Sessions>,
        link: String,
    ) -> Result<Vec<u8>, String> {
        let lease = state.lease()?;
        let (identity, dir) = lease.active().clone();
        let root = crate::config_dir(&app)?;
        let cache = Arc::clone(&searching.0);
        let sessions = Arc::clone(&sessions.0);
        tauri::async_runtime::spawn_blocking(move || {
            let _lease = lease;
            let _session = sessions.lock().map_err(|e| e.to_string())?;
            let device = crate::device_key(&root, &dir, &identity)?;
            tauri::async_runtime::block_on(super::join_group(
                GroupContext::new(&cache, &root, &dir, &identity, &device),
                &link,
            ))
        })
        .await
        .map_err(|e| e.to_string())?
    }

    #[tauri::command]
    pub(crate) async fn add_group_member(
        app: tauri::AppHandle,
        state: tauri::State<'_, crate::IdentityState>,
        searching: tauri::State<'_, SearchState>,
        sessions: tauri::State<'_, crate::chats::Sessions>,
        group_id: Vec<u8>,
        peer_id: String,
    ) -> Result<(), String> {
        let lease = state.lease()?;
        let (identity, dir) = lease.active().clone();
        let root = crate::config_dir(&app)?;
        let cache = Arc::clone(&searching.0);
        let sessions = Arc::clone(&sessions.0);
        tauri::async_runtime::spawn_blocking(move || {
            let _lease = lease;
            let _session = sessions.lock().map_err(|e| e.to_string())?;
            let device = crate::device_key(&root, &dir, &identity)?;
            tauri::async_runtime::block_on(super::add_group_member(
                GroupContext::new(&cache, &root, &dir, &identity, &device),
                &group_id,
                &peer_id,
            ))
        })
        .await
        .map_err(|e| e.to_string())?
    }

    #[tauri::command]
    pub(crate) async fn remove_group_member(
        app: tauri::AppHandle,
        state: tauri::State<'_, crate::IdentityState>,
        searching: tauri::State<'_, SearchState>,
        sessions: tauri::State<'_, crate::chats::Sessions>,
        group_id: Vec<u8>,
        target: String,
    ) -> Result<(), String> {
        let lease = state.lease()?;
        let (identity, dir) = lease.active().clone();
        let root = crate::config_dir(&app)?;
        let cache = Arc::clone(&searching.0);
        let sessions = Arc::clone(&sessions.0);
        tauri::async_runtime::spawn_blocking(move || {
            let _lease = lease;
            let _session = sessions.lock().map_err(|e| e.to_string())?;
            let device = crate::device_key(&root, &dir, &identity)?;
            tauri::async_runtime::block_on(super::remove_group_member(
                GroupContext::new(&cache, &root, &dir, &identity, &device),
                &group_id,
                &target,
            ))
        })
        .await
        .map_err(|e| e.to_string())?
    }

    #[tauri::command]
    pub(crate) async fn ban_group_member(
        app: tauri::AppHandle,
        state: tauri::State<'_, crate::IdentityState>,
        searching: tauri::State<'_, SearchState>,
        sessions: tauri::State<'_, crate::chats::Sessions>,
        group_id: Vec<u8>,
        target: String,
    ) -> Result<(), String> {
        let lease = state.lease()?;
        let (identity, dir) = lease.active().clone();
        let root = crate::config_dir(&app)?;
        let cache = Arc::clone(&searching.0);
        let sessions = Arc::clone(&sessions.0);
        tauri::async_runtime::spawn_blocking(move || {
            let _lease = lease;
            let _session = sessions.lock().map_err(|e| e.to_string())?;
            let device = crate::device_key(&root, &dir, &identity)?;
            tauri::async_runtime::block_on(super::ban_group_member(
                GroupContext::new(&cache, &root, &dir, &identity, &device),
                &group_id,
                &target,
            ))
        })
        .await
        .map_err(|e| e.to_string())?
    }

    #[tauri::command]
    pub(crate) async fn set_group_member_role(
        app: tauri::AppHandle,
        state: tauri::State<'_, crate::IdentityState>,
        searching: tauri::State<'_, SearchState>,
        sessions: tauri::State<'_, crate::chats::Sessions>,
        group_id: Vec<u8>,
        target: String,
        role: String,
    ) -> Result<(), String> {
        let lease = state.lease()?;
        let (identity, dir) = lease.active().clone();
        let root = crate::config_dir(&app)?;
        let cache = Arc::clone(&searching.0);
        let sessions = Arc::clone(&sessions.0);
        tauri::async_runtime::spawn_blocking(move || {
            let _lease = lease;
            let _session = sessions.lock().map_err(|e| e.to_string())?;
            let device = crate::device_key(&root, &dir, &identity)?;
            tauri::async_runtime::block_on(super::set_group_member_role(
                GroupContext::new(&cache, &root, &dir, &identity, &device),
                &group_id,
                &target,
                &role,
            ))
        })
        .await
        .map_err(|e| e.to_string())?
    }

    #[tauri::command]
    #[expect(
        clippy::too_many_arguments,
        reason = "Tauri extracts distinct invite policy command values by value"
    )]
    pub(crate) async fn create_group_invite(
        app: tauri::AppHandle,
        state: tauri::State<'_, crate::IdentityState>,
        searching: tauri::State<'_, SearchState>,
        sessions: tauri::State<'_, crate::chats::Sessions>,
        group_id: Vec<u8>,
        expires_at_ms: Option<i64>,
        max_uses: Option<u32>,
        approval: bool,
    ) -> Result<super::GroupInviteView, String> {
        let lease = state.lease()?;
        let (identity, dir) = lease.active().clone();
        let root = crate::config_dir(&app)?;
        let cache = Arc::clone(&searching.0);
        let sessions = Arc::clone(&sessions.0);
        tauri::async_runtime::spawn_blocking(move || {
            let _lease = lease;
            let _session = sessions.lock().map_err(|e| e.to_string())?;
            let device = crate::device_key(&root, &dir, &identity)?;
            tauri::async_runtime::block_on(super::create_group_invite(
                GroupContext::new(&cache, &root, &dir, &identity, &device),
                &group_id,
                expires_at_ms,
                max_uses,
                approval,
            ))
        })
        .await
        .map_err(|e| e.to_string())?
    }

    #[tauri::command]
    pub(crate) async fn approve_group_join_request(
        app: tauri::AppHandle,
        state: tauri::State<'_, crate::IdentityState>,
        searching: tauri::State<'_, SearchState>,
        sessions: tauri::State<'_, crate::chats::Sessions>,
        group_id: Vec<u8>,
        requester: String,
        request_id: Vec<u8>,
    ) -> Result<(), String> {
        let lease = state.lease()?;
        let (identity, dir) = lease.active().clone();
        let root = crate::config_dir(&app)?;
        let cache = Arc::clone(&searching.0);
        let sessions = Arc::clone(&sessions.0);
        tauri::async_runtime::spawn_blocking(move || {
            let _lease = lease;
            let _session = sessions.lock().map_err(|e| e.to_string())?;
            let device = crate::device_key(&root, &dir, &identity)?;
            tauri::async_runtime::block_on(super::approve_group_join_request(
                GroupContext::new(&cache, &root, &dir, &identity, &device),
                &group_id,
                &requester,
                &request_id,
            ))
        })
        .await
        .map_err(|e| e.to_string())?
    }

    #[tauri::command]
    #[expect(
        clippy::needless_pass_by_value,
        reason = "Tauri extracts command state by value"
    )]
    pub(crate) fn pending_group_invites(
        state: tauri::State<'_, crate::IdentityState>,
    ) -> Result<Vec<super::GroupJoinRequestView>, String> {
        let lease = state.lease()?;
        let (identity, dir) = lease.active();
        super::pending_group_invites(dir, identity)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invite_link_roundtrip_and_rejects_tampering() {
        let invite = GroupInvite {
            group_id: vec![7; 32],
            link_id: [8; 16],
            creator: "ab".repeat(32),
            secret: [9; 32],
            created_epoch: 4,
            expires_at_ms: Some(1_700_000_000_000),
            max_uses: Some(3),
            approval: true,
        };
        let link = encode_invite(&invite);
        let decoded = decode_invite(&link).unwrap();
        assert_eq!(decoded.group_id, invite.group_id);
        assert_eq!(decoded.link_id, invite.link_id);
        assert_eq!(decoded.creator, invite.creator);
        assert_eq!(decoded.secret, invite.secret);
        assert_eq!(decoded.created_epoch, invite.created_epoch);
        assert_eq!(decoded.expires_at_ms, invite.expires_at_ms);
        assert_eq!(decoded.max_uses, invite.max_uses);
        assert_eq!(decoded.approval, invite.approval);
        let mut tampered = link.clone();
        tampered.push('0');
        assert_eq!(decode_invite(&tampered).err().unwrap(), "invite");
        assert_eq!(
            decode_invite("dyapp/group-invite/v1?group=00")
                .err()
                .unwrap(),
            "invite"
        );
    }
}
