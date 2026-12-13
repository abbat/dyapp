//! Loopback-only search provider for the Android pagination instrumentation.
use dyapp_identity::{Identity, SignedRecord};
use dyapp_p2p_net::proto::{
    node_request, search_request, NodeInfo, NodeResponse, Role, SearchHit, SearchResponse, Status,
};
use dyapp_p2p_net::{build_configured_swarm, BehaviourEvent, SwarmOptions};
use dyapp_profile::Profile;
use libp2p::futures::StreamExt;
use libp2p::kad::RecordKey;
use libp2p::multiaddr::Protocol;
use libp2p::request_response::{Event, Message};
use libp2p::swarm::SwarmEvent;
use std::io::{self, Write};
use std::net::Ipv4Addr;
use std::time::Duration;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
const CURSOR: [u8; 40] = [1; 40];
const TEST_PROFILE_POW: u32 = 4;
const TEST_NODE_POW: u32 = 8;

struct Fixture {
    returning: Identity,
    newcomer: Identity,
    invalid: Identity,
}

impl Fixture {
    fn new() -> Result<Self> {
        Ok(Self {
            returning: Identity::try_generate()?,
            newcomer: Identity::try_generate()?,
            invalid: Identity::try_generate()?,
        })
    }

    fn query(&self, query: &dyapp_p2p_net::proto::SearchQuery) -> Result<SearchResponse> {
        if !query.conditions.is_empty() {
            return Err("continuation changed the original query".into());
        }
        let (hits, next_cursor) = match query.cursor.as_deref() {
            Some([]) => (vec![hit(&self.returning, 1)], Some(CURSOR.to_vec())),
            Some(cursor) if cursor == CURSOR => (
                vec![
                    hit(&self.returning, 2),
                    hit(&self.newcomer, 1),
                    hit(&self.invalid, 1),
                ],
                None,
            ),
            _ => return Err("unexpected search cursor".into()),
        };
        Ok(SearchResponse {
            status: Status::Ok.into(),
            hits,
            next_cursor,
            ..SearchResponse::default()
        })
    }

    fn records(&self, get: &dyapp_p2p_net::proto::SearchGet) -> Result<SearchResponse> {
        let mut requested = get.keys.clone();
        requested.sort_unstable();
        let mut continuation = [
            key(&self.returning),
            key(&self.newcomer),
            key(&self.invalid),
        ];
        continuation.sort_unstable();
        let records = if requested == [key(&self.returning)] {
            vec![record(&self.returning, 1, "DE")?]
        } else if requested == continuation {
            let mut invalid = record(&self.invalid, 1, "US")?;
            invalid.signature.fill(0);
            vec![
                record(&self.returning, 2, "FR")?,
                record(&self.newcomer, 1, "GB")?,
                invalid,
            ]
        } else {
            return Err("unexpected search get keys".into());
        };
        Ok(SearchResponse {
            status: Status::Ok.into(),
            records,
            ..SearchResponse::default()
        })
    }
}

fn key(identity: &Identity) -> Vec<u8> {
    dyapp_identity::key_hash(&identity.public_key()).to_vec()
}

fn hit(identity: &Identity, version: u64) -> SearchHit {
    SearchHit {
        key: key(identity),
        version,
    }
}

fn record(identity: &Identity, version: u64, country: &str) -> Result<SignedRecord> {
    let nonce = dyapp_profile::solve(&identity.public_key(), TEST_PROFILE_POW, 0, 65_536)
        .map_err(|_| "fixture profile proof exhausted")?;
    Ok(Profile {
        version,
        country: country.to_owned(),
        pow_bits: TEST_PROFILE_POW,
        pow_nonce: nonce,
        ..Profile::default()
    }
    .sign(identity))
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let fixture = Fixture::new()?;
    let (mut server, address) = listen().await?;
    report_ready(&fixture, &address)?;
    serve(&mut server, &fixture).await
}

async fn listen() -> Result<(
    Box<libp2p::Swarm<dyapp_p2p_net::Behaviour>>,
    libp2p::Multiaddr,
)> {
    let options = SwarmOptions {
        search: true,
        ..SwarmOptions::default()
    };
    let key = dyapp_p2p_net::generate_pow_keypair(TEST_NODE_POW)?;
    let mut server = Box::new(build_configured_swarm(key, options)?);
    server.listen_on("/ip4/127.0.0.1/tcp/0".parse()?)?;
    let address = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let SwarmEvent::NewListenAddr { address, .. } = server.select_next_some().await {
                break address;
            }
        }
    })
    .await?;
    // The guest reaches the host loopback through the emulator router.
    let advertised = std::iter::once(Protocol::Ip4(Ipv4Addr::new(10, 0, 2, 2)))
        .chain(address.iter().skip(1))
        .collect();
    server.add_external_address(advertised);
    server
        .behaviour_mut()
        .kad
        .start_providing(RecordKey::new(&dyapp_p2p_net::SEARCH_KEY))?;
    Ok((server, address))
}

fn report_ready(fixture: &Fixture, address: &libp2p::Multiaddr) -> Result<()> {
    println!(
        "{}",
        serde_json::json!({
            "address": address.to_string(),
            "returning": fixture.returning.peer_id(),
            "newcomer": fixture.newcomer.peer_id(),
            "invalid": fixture.invalid.peer_id(),
        })
    );
    io::stdout().flush()?;
    Ok(())
}

fn node_response(request: dyapp_p2p_net::proto::NodeRequest) -> NodeResponse {
    if !matches!(request.request, Some(node_request::Request::Info(_))) {
        return NodeResponse {
            status: Status::Unsupported.into(),
            ..NodeResponse::default()
        };
    }
    NodeResponse {
        status: Status::Ok.into(),
        info: Some(NodeInfo {
            roles: vec![Role::Search.into()],
            search_fields: vec![dyapp_p2p_net::search_results::BIRTH_AGE],
            server_time: dyapp_client::now(),
            ..NodeInfo::default()
        }),
        ..NodeResponse::default()
    }
}

async fn serve(
    server: &mut libp2p::Swarm<dyapp_p2p_net::Behaviour>,
    fixture: &Fixture,
) -> Result<()> {
    loop {
        match server.select_next_some().await {
            SwarmEvent::Behaviour(BehaviourEvent::Node(Event::Message {
                message:
                    Message::Request {
                        request, channel, ..
                    },
                ..
            })) => {
                let response = node_response(request);
                let _ = server.behaviour_mut().node.send_response(channel, response);
            }
            SwarmEvent::Behaviour(BehaviourEvent::Search(Event::Message {
                message:
                    Message::Request {
                        request, channel, ..
                    },
                ..
            })) => {
                let response = match request.request {
                    Some(search_request::Request::Query(query)) => fixture.query(&query)?,
                    Some(search_request::Request::Get(get)) => fixture.records(&get)?,
                    _ => SearchResponse {
                        status: Status::Unsupported.into(),
                        ..SearchResponse::default()
                    },
                };
                let _ = server
                    .behaviour_mut()
                    .search
                    .send_response(channel, response);
            }
            _ => {}
        }
    }
}
