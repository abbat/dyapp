//! Debug-only untrusted key-package and group reply fixtures.

use dyapp_client::Node;
use dyapp_identity::{Domain, Identity};
use dyapp_p2p_net::{build_configured_swarm, proto, BehaviourEvent, Protocols, SwarmOptions};
use libp2p::{
    futures::StreamExt,
    identity::Keypair,
    request_response::{Event, Message},
    swarm::SwarmEvent,
    Multiaddr,
};
use prost::Message as _;
use std::sync::Arc;
use tokio::task::JoinHandle;

/// A valid topic for the group fixture.
pub(crate) const TOPIC: [u8; 32] = [5; 32];
/// A cursor position that must advance in a valid reply.
pub(crate) const AFTER_SEQ: u64 = 7;

fn owner(identity: &Identity) -> Option<dyapp_profile::VerifiedProfile> {
    let profile = dyapp_profile::Profile {
        version: 1,
        ..Default::default()
    };
    dyapp_profile::verify(&profile.sign(identity)).ok()
}

fn key_response(
    selector: u8,
    data: &[u8],
    identity: &Identity,
    wrong: &Identity,
) -> proto::KeyPackageResponse {
    let record = proto::KeyPackageRecord {
        owner: identity.peer_id().into_bytes(),
        mailbox: dyapp_client::mailbox(&identity.public_key()).to_vec(),
        package: data.to_vec(),
        expires: u64::MAX,
        last_resort: false,
        revision: 0,
    };
    let mut signed = if selector & 3 == 2 {
        wrong.sign(Domain::KeyPackage, record.encode_to_vec())
    } else if selector & 3 == 3 {
        identity.sign(Domain::KeyPackage, data.to_vec())
    } else {
        identity.sign(Domain::KeyPackage, record.encode_to_vec())
    };
    if selector & 3 == 1 {
        if let Some(first) = signed.signature.first_mut() {
            *first ^= 1;
        }
    }
    proto::KeyPackageResponse {
        status: proto::Status::Ok.into(),
        record: Some(signed),
        ..Default::default()
    }
}

fn group_response(selector: u8, data: &[u8]) -> proto::MailboxResponse {
    let topic = if selector & 3 == 2 { [6; 32] } else { TOPIC };
    let envelope = proto::Envelope {
        id: vec![9; 16],
        mailbox: topic.to_vec(),
        ciphertext: data.to_vec(),
        ..Default::default()
    };
    let payload = if selector & 3 == 1 {
        data.to_vec()
    } else {
        envelope.encode_to_vec()
    };
    let record = dyapp_identity::SignedRecord {
        public_key: vec![1; 32],
        payload,
        signature: Vec::new(),
    };
    proto::MailboxResponse {
        status: proto::Status::Ok.into(),
        envelopes: vec![record],
        more: true,
        next_seq: if selector & 3 == 3 {
            AFTER_SEQ
        } else {
            AFTER_SEQ + 1
        },
        ..Default::default()
    }
}

async fn serve_key(response: proto::KeyPackageResponse) -> Option<(Multiaddr, JoinHandle<()>)> {
    let mut server =
        build_configured_swarm(Keypair::generate_ed25519(), SwarmOptions::default()).ok()?;
    server
        .listen_on("/ip4/127.0.0.1/tcp/0".parse().ok()?)
        .ok()?;
    let address = loop {
        if let SwarmEvent::NewListenAddr { address, .. } = server.select_next_some().await {
            break address;
        }
    };
    let task = tokio::spawn(async move {
        loop {
            let event = server.select_next_some().await;
            let SwarmEvent::Behaviour(BehaviourEvent::KeyPackage(Event::Message {
                message: Message::Request { channel, .. },
                ..
            })) = event
            else {
                continue;
            };
            let _ = server
                .behaviour_mut()
                .key_package
                .send_response(channel, response.clone());
        }
    });
    Some((address, task))
}

async fn serve_group(response: proto::MailboxResponse) -> Option<(Multiaddr, JoinHandle<()>)> {
    let mut server =
        build_configured_swarm(Keypair::generate_ed25519(), SwarmOptions::default()).ok()?;
    server
        .listen_on("/ip4/127.0.0.1/tcp/0".parse().ok()?)
        .ok()?;
    let address = loop {
        if let SwarmEvent::NewListenAddr { address, .. } = server.select_next_some().await {
            break address;
        }
    };
    let task = tokio::spawn(async move {
        loop {
            let event = server.select_next_some().await;
            let SwarmEvent::Behaviour(BehaviourEvent::Mailbox(Event::Message {
                message: Message::Request { channel, .. },
                ..
            })) = event
            else {
                continue;
            };
            let _ = server
                .behaviour_mut()
                .mailbox
                .send_response(channel, response.clone());
        }
    });
    Some((address, task))
}

fn runtime() -> Option<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()
}

/// Exercise one key-package response with a real mock node.
pub(crate) fn fetch_key_package(
    selector: u8,
    data: &[u8],
    identity: &Identity,
    wrong: &Identity,
) -> Option<()> {
    runtime()?.block_on(async {
        let (address, task) = serve_key(key_response(selector, data, identity, wrong)).await?;
        let mut node = Node::connect(address, Arc::new(Protocols::public()))
            .await
            .ok()?;
        let result = node
            .fetch_key_package(
                &owner(identity)?,
                &dyapp_client::mailbox(&identity.public_key()),
            )
            .await;
        task.abort();
        match selector & 3 {
            0 => {
                if result.ok()? != data {
                    return None;
                }
            }
            1 | 2 => {
                result.err()?;
            }
            _ => {
                let _ = result;
            }
        }
        Some(())
    })
}

/// Exercise one group response with a real mock node.
pub(crate) fn fetch_group(selector: u8, data: &[u8]) -> Option<()> {
    runtime()?.block_on(async {
        let (address, task) = serve_group(group_response(selector, data)).await?;
        let mut node = Node::connect(address, Arc::new(Protocols::public()))
            .await
            .ok()?;
        let result = node.fetch_group(&TOPIC, AFTER_SEQ, 1).await;
        task.abort();
        match selector & 3 {
            0 => {
                let page = result.ok()?;
                if page.envelopes.len() != 1 || page.next_seq != Some(AFTER_SEQ + 1) {
                    return None;
                }
            }
            2 | 3 => {
                result.err()?;
            }
            _ => {
                let _ = result;
            }
        }
        Some(())
    })
}
