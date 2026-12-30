use super::{Error, Session};
use crate::chat;
use crate::store::groups::{GroupLink, GroupState};
use aes_gcm::aead::{Aead, Payload};
use aes_gcm::{Aes256Gcm, KeyInit};
use dyapp_identity::{Domain, SignedRecord};
use dyapp_p2p_net::proto::EnvelopeClass;
use dyapp_profile::{DeviceCertificate, VerifiedProfile};
use prost::Message as _;
use subtle::ConstantTimeEq as _;

const NONCE_BYTES: usize = 12;

/// Parameters of a versioned invite link shared with a prospective group member.
pub struct GroupInvite {
    /// Identifier of the group to join.
    pub group_id: Vec<u8>,
    /// Unique identifier of this invite link.
    pub link_id: [u8; 16],
    /// Peer ID of the member that created the link.
    pub creator: String,
    /// Secret used to authenticate the join request; never serialize it into logs.
    pub secret: [u8; 32],
    /// Group epoch at which the link was created.
    pub created_epoch: u64,
    /// Optional expiration time in milliseconds since the Unix epoch.
    pub expires_at_ms: Option<i64>,
    /// Optional maximum number of admissions through this link.
    pub max_uses: Option<u32>,
    /// Whether a current owner/admin must approve the request.
    pub approval: bool,
}

/// Canonical join request carried in a sealed mailbox envelope.
#[derive(PartialEq, Eq)]
pub struct GroupJoinRequest {
    /// Unique identifier used to deduplicate and approve this request.
    pub request_id: [u8; 16],
    /// Peer ID of the prospective member.
    pub requester: String,
    /// Mailbox derived from the requester's device certificate.
    pub device: [u8; 32],
    /// Identifier of the requested group.
    pub group_id: Vec<u8>,
    /// Identifier of the invite used for this request.
    pub link_id: [u8; 16],
    /// Group epoch at which the invite was created.
    pub created_epoch: u64,
    /// Authentication proof derived from the invite secret.
    pub proof: [u8; 32],
}

fn random<const N: usize>() -> Result<[u8; N], Error> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|_| Error::Mls(dyapp_messaging::mls::Error::State))?;
    Ok(bytes)
}

fn aad(group_id: &[u8], link_id: &[u8; 16]) -> Vec<u8> {
    [
        u16::try_from(group_id.len())
            .unwrap_or(u16::MAX)
            .to_be_bytes()
            .as_slice(),
        group_id,
        link_id,
    ]
    .concat()
}

fn seal(
    secret: &[u8; 32],
    group_id: &[u8],
    link_id: &[u8; 16],
    key: &[u8; 32],
) -> Result<Vec<u8>, Error> {
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|_| Error::Mls(dyapp_messaging::mls::Error::State))?;
    let nonce = random::<NONCE_BYTES>()?;
    let encrypted = cipher
        .encrypt(
            &nonce.into(),
            Payload {
                msg: secret,
                aad: &aad(group_id, link_id),
            },
        )
        .map_err(|_| Error::Mls(dyapp_messaging::mls::Error::State))?;
    Ok([nonce.as_slice(), encrypted.as_slice()].concat())
}

fn open(
    sealed: &[u8],
    group_id: &[u8],
    link_id: &[u8; 16],
    key: &[u8; 32],
) -> Result<[u8; 32], Error> {
    let (nonce, encrypted) = sealed
        .split_at_checked(NONCE_BYTES)
        .ok_or(Error::Invalidated)?;
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|_| Error::Mls(dyapp_messaging::mls::Error::State))?;
    let nonce: [u8; NONCE_BYTES] = nonce.try_into().map_err(|_| Error::Invalidated)?;
    let secret = cipher
        .decrypt(
            &nonce.into(),
            Payload {
                msg: encrypted,
                aad: &aad(group_id, link_id),
            },
        )
        .map_err(|_| Error::Invalidated)?;
    secret.try_into().map_err(|_| Error::Invalidated)
}

fn canonical(request: &GroupJoinRequest) -> Vec<u8> {
    [
        b"dyapp/group-join/v1\0".as_slice(),
        &request.request_id,
        &u16::try_from(request.requester.len())
            .unwrap_or(u16::MAX)
            .to_be_bytes(),
        request.requester.as_bytes(),
        &request.device,
        &u16::try_from(request.group_id.len())
            .unwrap_or(u16::MAX)
            .to_be_bytes(),
        &request.group_id,
        &request.link_id,
        &request.created_epoch.to_be_bytes(),
    ]
    .concat()
}

fn proof(secret: &[u8; 32], request: &GroupJoinRequest) -> [u8; 32] {
    dyapp_identity::hmac_sha256(secret, &canonical(request))
}

fn valid_device_certificate(certificate: &SignedRecord, device: &[u8; 32]) -> bool {
    certificate.verify(Domain::DeviceCertificate).is_ok()
        && DeviceCertificate::decode(certificate.payload.as_slice())
            .is_ok_and(|certificate| certificate.device_key == device)
}

fn check_device(
    requester: &str,
    device: &[u8; 32],
    profiles: &[VerifiedProfile],
) -> Result<(), Error> {
    let owner = profiles
        .iter()
        .find(|owner| owner.peer_id == requester)
        .ok_or_else(|| {
            Error::Mls(dyapp_messaging::mls::Error::UnknownOwner(
                requester.to_owned(),
            ))
        })?;
    let valid = owner
        .profile
        .devices
        .iter()
        .any(|certificate| valid_device_certificate(certificate, device));
    if valid {
        Ok(())
    } else {
        Err(Error::Mls(dyapp_messaging::mls::Error::Credential))
    }
}

impl GroupJoinRequest {
    /// Encode the canonical request and its proof for mailbox transport.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        [canonical(self), self.proof.to_vec()].concat()
    }

    /// Decode a canonical request and reject a wrong version, malformed fields or trailing bytes.
    ///
    /// # Errors
    /// Returns an MLS unexpected-input error for an invalid representation.
    pub fn decode(bytes: &[u8]) -> Result<Self, Error> {
        let bytes = bytes
            .strip_prefix(b"dyapp/group-join/v1\0")
            .ok_or(Error::Mls(dyapp_messaging::mls::Error::Unexpected))?;
        let mut cursor = 0usize;
        let request_id = take_array(bytes, &mut cursor, 16)?;
        let requester_len = u16::from_be_bytes(take_array(bytes, &mut cursor, 2)?) as usize;
        let requester = String::from_utf8(take(bytes, &mut cursor, requester_len)?.to_vec())
            .map_err(|_| Error::Mls(dyapp_messaging::mls::Error::Unexpected))?;
        let device = take_array(bytes, &mut cursor, 32)?;
        let group_len = u16::from_be_bytes(take_array(bytes, &mut cursor, 2)?) as usize;
        let group_id = take(bytes, &mut cursor, group_len)?.to_vec();
        let link_id = take_array(bytes, &mut cursor, 16)?;
        let created_epoch = u64::from_be_bytes(take_array(bytes, &mut cursor, 8)?);
        let proof = take_array(bytes, &mut cursor, 32)?;
        if cursor != bytes.len() {
            return Err(Error::Mls(dyapp_messaging::mls::Error::Unexpected));
        }
        Ok(Self {
            request_id,
            requester,
            device,
            group_id,
            link_id,
            created_epoch,
            proof,
        })
    }
}

fn take<'a>(bytes: &'a [u8], cursor: &mut usize, length: usize) -> Result<&'a [u8], Error> {
    let end = cursor
        .checked_add(length)
        .ok_or(Error::Mls(dyapp_messaging::mls::Error::Unexpected))?;
    let part = bytes
        .get(*cursor..end)
        .ok_or(Error::Mls(dyapp_messaging::mls::Error::Unexpected))?;
    *cursor = end;
    Ok(part)
}

fn take_array<const N: usize>(
    bytes: &[u8],
    cursor: &mut usize,
    length: usize,
) -> Result<[u8; N], Error> {
    take(bytes, cursor, length)?
        .try_into()
        .map_err(|_| Error::Mls(dyapp_messaging::mls::Error::Unexpected))
}

fn invite_hex<const N: usize>(value: &str) -> Result<[u8; N], Error> {
    let width = N
        .checked_mul(2)
        .ok_or(Error::Mls(dyapp_messaging::mls::Error::Unexpected))?;
    if value.len() != width || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(Error::Mls(dyapp_messaging::mls::Error::Unexpected));
    }
    let mut result = [0; N];
    for (index, byte) in result.iter_mut().enumerate() {
        let start = index
            .checked_mul(2)
            .ok_or(Error::Mls(dyapp_messaging::mls::Error::Unexpected))?;
        let end = start
            .checked_add(2)
            .ok_or(Error::Mls(dyapp_messaging::mls::Error::Unexpected))?;
        let pair = value
            .get(start..end)
            .ok_or(Error::Mls(dyapp_messaging::mls::Error::Unexpected))?;
        *byte = u8::from_str_radix(pair, 16)
            .map_err(|_| Error::Mls(dyapp_messaging::mls::Error::Unexpected))?;
    }
    Ok(result)
}

fn invite_field<'a>(
    fields: &mut impl Iterator<Item = &'a str>,
    prefix: &str,
) -> Result<&'a str, Error> {
    fields
        .next()
        .ok_or(Error::Mls(dyapp_messaging::mls::Error::Unexpected))?
        .strip_prefix(prefix)
        .ok_or(Error::Mls(dyapp_messaging::mls::Error::Unexpected))
}

fn optional_i64(value: &str) -> Result<Option<i64>, Error> {
    if value == "-" {
        Ok(None)
    } else {
        value
            .parse()
            .map(Some)
            .map_err(|_| Error::Mls(dyapp_messaging::mls::Error::Unexpected))
    }
}

fn optional_u32(value: &str) -> Result<Option<u32>, Error> {
    if value == "-" {
        Ok(None)
    } else {
        value
            .parse()
            .map(Some)
            .map_err(|_| Error::Mls(dyapp_messaging::mls::Error::Unexpected))
    }
}

fn decode_creator<'a>(fields: &mut impl Iterator<Item = &'a str>) -> Result<String, Error> {
    let creator = invite_field(fields, "creator=")?;
    if creator.len() != 64 || !creator.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(Error::Mls(dyapp_messaging::mls::Error::Unexpected));
    }
    Ok(creator.to_owned())
}

type InviteOptions = (String, u64, Option<i64>, Option<u32>, bool);

fn decode_options<'a>(fields: &mut impl Iterator<Item = &'a str>) -> Result<InviteOptions, Error> {
    let creator = decode_creator(fields)?;
    let created_epoch = invite_field(fields, "epoch=")?
        .parse()
        .map_err(|_| Error::Mls(dyapp_messaging::mls::Error::Unexpected))?;
    let expires_at_ms = optional_i64(invite_field(fields, "expires=")?)?;
    let max_uses = optional_u32(invite_field(fields, "maxUses=")?)?;
    let approval = match invite_field(fields, "approval=")? {
        "0" => false,
        "1" => true,
        _ => return Err(Error::Mls(dyapp_messaging::mls::Error::Unexpected)),
    };
    if fields.next().is_some() {
        return Err(Error::Mls(dyapp_messaging::mls::Error::Unexpected));
    }
    Ok((
        creator.clone(),
        created_epoch,
        expires_at_ms,
        max_uses,
        approval,
    ))
}

impl GroupInvite {
    /// Encode the versioned invite link without logging its secret.
    #[must_use]
    pub fn encode(&self) -> String {
        let optional = |value: Option<i64>| value.map_or_else(|| "-".into(), |v| v.to_string());
        let uses = |value: Option<u32>| value.map_or_else(|| "-".into(), |v| v.to_string());
        format!(
            "dyapp/group-invite/v1?group={}&link={}&secret={}&creator={}&epoch={}&expires={}&maxUses={}&approval={}",
            dyapp_identity::hex(&self.group_id),
            dyapp_identity::hex(&self.link_id),
            dyapp_identity::hex(&self.secret),
            self.creator,
            self.created_epoch,
            optional(self.expires_at_ms),
            uses(self.max_uses),
            u8::from(self.approval),
        )
    }

    /// Decode and validate a versioned invite link.
    ///
    /// # Errors
    /// Returns an unexpected-input error for invalid fields, lengths or trailing content.
    pub fn decode(value: &str) -> Result<Self, Error> {
        let mut fields = value.split('&');
        let group_id: [u8; 16] =
            invite_hex(invite_field(&mut fields, "dyapp/group-invite/v1?group=")?)?;
        let link_id = invite_hex(invite_field(&mut fields, "link=")?)?;
        let secret = invite_hex(invite_field(&mut fields, "secret=")?)?;
        let (creator, created_epoch, expires_at_ms, max_uses, approval) =
            decode_options(&mut fields)?;
        Ok(Self {
            group_id: group_id.to_vec(),
            link_id,
            creator,
            secret,
            created_epoch,
            expires_at_ms,
            max_uses,
            approval,
        })
    }

    /// Build and authenticate a join request for the requester's device.
    ///
    /// # Errors
    /// Returns an unknown-owner or device-binding error when the current profiles do not admit it.
    pub fn join_request(
        &self,
        requester: &str,
        device: [u8; 32],
        request_id: [u8; 16],
        profiles: &[VerifiedProfile],
    ) -> Result<GroupJoinRequest, Error> {
        check_device(requester, &device, profiles)?;
        let mut request = GroupJoinRequest {
            request_id,
            requester: requester.to_owned(),
            device,
            group_id: self.group_id.clone(),
            link_id: self.link_id,
            created_epoch: self.created_epoch,
            proof: [0; 32],
        };
        request.proof = proof(&self.secret, &request);
        Ok(request)
    }
}

fn ensure_link_creator(
    members: &[crate::store::groups::GroupMember],
    created_by: &str,
) -> Result<(), Error> {
    if members
        .iter()
        .any(|member| member.peer_id == created_by && member.state == GroupState::Member)
    {
        Ok(())
    } else {
        Err(Error::UnauthorizedGroup)
    }
}

impl Session {
    /// Create and seal a bounded invite link for an owner/admin.
    ///
    /// # Errors
    /// Returns unknown-group, unauthorized, storage, random-source or sealing errors.
    pub fn create_group_invite(
        &mut self,
        group_id: &[u8],
        expires_at_ms: Option<i64>,
        max_uses: Option<u32>,
        approval: bool,
        seal_key: &[u8; 32],
    ) -> Result<GroupInvite, Error> {
        let group = self
            .groups
            .iter()
            .find(|group| group.id() == group_id)
            .ok_or(Error::UnknownGroup)?;
        let metadata = group.metadata()?;
        super::authorize_membership(&metadata, self.store.owner_peer_id())?;
        let link_id = random()?;
        let secret = random()?;
        let invite = GroupInvite {
            group_id: group_id.to_vec(),
            link_id,
            creator: self.store.owner_peer_id().to_owned(),
            secret,
            created_epoch: metadata.epoch,
            expires_at_ms,
            max_uses,
            approval,
        };
        self.store.save_group_link(&GroupLink {
            group_id: group_id.to_vec(),
            link_id,
            sealed_secret: seal(&secret, group_id, &link_id, seal_key)?,
            created_by: invite.creator.clone(),
            created_epoch: invite.created_epoch,
            revoked_epoch: None,
            expires_at_ms,
            max_uses,
            approval,
        })?;
        Ok(invite)
    }

    /// Prepare a durable join request for every device of the link creator.
    ///
    /// # Errors
    /// Returns unknown-owner, device-binding, storage or sealing errors.
    pub fn prepare_group_join_request(
        &mut self,
        invite: &GroupInvite,
        requester: &str,
        device: [u8; 32],
        request_id: [u8; 16],
        profiles: &[VerifiedProfile],
        seal_key: &[u8; 32],
    ) -> Result<Vec<crate::PreparedEnvelope>, Error> {
        let request = invite.join_request(requester, device, request_id, profiles)?;
        let creator = profiles
            .iter()
            .find(|owner| owner.peer_id == invite.creator)
            .ok_or_else(|| {
                Error::Mls(dyapp_messaging::mls::Error::UnknownOwner(
                    invite.creator.clone(),
                ))
            })?;
        let deliveries = creator
            .profile
            .devices
            .iter()
            .map(|certificate| {
                Ok(chat::Delivery {
                    mailbox: chat::device_mailbox(certificate)?,
                    mls: request.encode(),
                })
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let writes =
            super::super::prepare(&self.store, deliveries, EnvelopeClass::Message, seal_key)?;
        let device = self.device.as_ref().ok_or(Error::Invalidated)?;
        self.store
            .stage_outbound(&device.seal(seal_key)?, &writes)?;
        Ok(writes)
    }

    /// Read pending join requests in deterministic group/requester/ID order.
    ///
    /// # Errors
    /// Returns storage or malformed-pending-request errors.
    pub fn pending_group_join_requests(&self) -> Result<Vec<GroupJoinRequest>, Error> {
        self.store
            .pending_group_join_requests()?
            .into_iter()
            .map(|(group_id, bytes)| {
                let request = GroupJoinRequest::decode(&bytes)?;
                if request.group_id == group_id {
                    Ok(request)
                } else {
                    Err(Error::Store(crate::store::Error::InvalidSetting))
                }
            })
            .collect()
    }

    /// Approve a verified join request and return its Welcome and Commit writes.
    ///
    /// # Errors
    /// Returns unauthorized, replay, unknown-group, profile/MLS validation or storage errors.
    pub fn approve_group_join_request(
        &mut self,
        request: &GroupJoinRequest,
        packages: &[(Vec<u8>, Vec<u8>)],
        profiles: &[VerifiedProfile],
        seal_key: &[u8; 32],
    ) -> Result<Vec<crate::PreparedEnvelope>, Error> {
        self.verify_group_join_request(request, profiles, seal_key)?;
        let group = self
            .groups
            .iter()
            .find(|group| group.id() == request.group_id)
            .ok_or(Error::UnknownGroup)?;
        let metadata = group.metadata()?;
        super::authorize_membership(&metadata, self.store.owner_peer_id())?;
        self.add_group_member_with_source(
            &request.group_id,
            packages,
            profiles,
            seal_key,
            Some(request.link_id),
            Some((&request.requester, request.request_id)),
        )
    }

    /// Revoke an invite link at the group's current epoch.
    ///
    /// # Errors
    /// Returns unknown-group, unauthorized or storage errors.
    pub fn revoke_group_invite(
        &mut self,
        group_id: &[u8],
        link_id: &[u8; 16],
    ) -> Result<bool, Error> {
        let group = self
            .groups
            .iter()
            .find(|group| group.id() == group_id)
            .ok_or(Error::UnknownGroup)?;
        let metadata = group.metadata()?;
        super::authorize_membership(&metadata, self.store.owner_peer_id())?;
        Ok(self
            .store
            .revoke_group_link(group_id, link_id, metadata.epoch)?)
    }

    /// Verify device binding, capability proof and current link/member state.
    ///
    /// # Errors
    /// Returns unauthorized, unknown-owner, storage, sealing-key or clock-range errors.
    pub fn verify_group_join_request(
        &self,
        request: &GroupJoinRequest,
        profiles: &[VerifiedProfile],
        seal_key: &[u8; 32],
    ) -> Result<(), Error> {
        check_device(&request.requester, &request.device, profiles)?;
        let link = self
            .store
            .group_links(&request.group_id)?
            .into_iter()
            .find(|link| link.link_id == request.link_id)
            .ok_or(Error::UnauthorizedGroup)?;
        if link.created_epoch != request.created_epoch || link.revoked_epoch.is_some() {
            return Err(Error::UnauthorizedGroup);
        }
        let now = i64::try_from(crate::now_ms()).map_err(crate::clock_range)?;
        if link.expires_at_ms.is_some_and(|expiry| expiry <= now) {
            return Err(Error::UnauthorizedGroup);
        }
        let members = self.store.group_members(&request.group_id)?;
        ensure_link_creator(&members, &link.created_by)?;
        let uses = members
            .into_iter()
            .filter(|member| member.via_link == Some(request.link_id))
            .count();
        if link
            .max_uses
            .is_some_and(|maximum| uses >= maximum as usize)
        {
            return Err(Error::UnauthorizedGroup);
        }
        if self
            .store
            .group_members(&request.group_id)?
            .into_iter()
            .any(|member| member.peer_id == request.requester && member.state == GroupState::Banned)
        {
            return Err(Error::UnauthorizedGroup);
        }
        let secret = open(
            &link.sealed_secret,
            &request.group_id,
            &request.link_id,
            seal_key,
        )?;
        if bool::from(proof(&secret, request).ct_eq(&request.proof)) {
            Ok(())
        } else {
            Err(Error::UnauthorizedGroup)
        }
    }
}
