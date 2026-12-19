//! Loopback-only search provider for Android and iOS pagination tests.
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

#[derive(Clone, Copy)]
enum Scenario {
    Android,
    Pages,
    Empty,
    Malformed,
    Timeout,
}

impl Scenario {
    fn from_args() -> Result<Self> {
        match std::env::args().nth(1).as_deref() {
            None => Ok(Self::Android),
            Some("ios-pages") => Ok(Self::Pages),
            Some("ios-empty") => Ok(Self::Empty),
            Some("ios-malformed") => Ok(Self::Malformed),
            Some("ios-timeout") => Ok(Self::Timeout),
            Some(_) => Err("unknown search fixture scenario".into()),
        }
    }

    fn listen_address(self) -> &'static str {
        match self {
            Self::Android => "/ip4/127.0.0.1/tcp/0",
            Self::Pages => "/ip4/127.0.0.1/tcp/33449",
            Self::Empty => "/ip4/127.0.0.1/tcp/33450",
            Self::Malformed => "/ip4/127.0.0.1/tcp/33451",
            Self::Timeout => "/ip4/127.0.0.1/tcp/33452",
        }
    }
}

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

    fn records(
        &self,
        get: &dyapp_p2p_net::proto::SearchGet,
        scenario: Scenario,
    ) -> Result<SearchResponse> {
        let mut requested = get.keys.clone();
        requested.sort_unstable();
        let mut continuation = [
            key(&self.returning),
            key(&self.newcomer),
            key(&self.invalid),
        ];
        continuation.sort_unstable();
        let records = if requested == [key(&self.returning)] {
            let company = if matches!(scenario, Scenario::Android) {
                "Acme; Inc"
            } else {
                ""
            };
            vec![record(&self.returning, 1, "DE", company)?]
        } else if requested == continuation {
            let mut invalid = record(&self.invalid, 1, "US", "")?;
            invalid.signature.fill(0);
            vec![
                record(&self.returning, 2, "FR", "")?,
                record(&self.newcomer, 1, "GB", "")?,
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

fn record(identity: &Identity, version: u64, country: &str, company: &str) -> Result<SignedRecord> {
    let nonce = dyapp_profile::solve(&identity.public_key(), TEST_PROFILE_POW, 0, 65_536)
        .map_err(|_| "fixture profile proof exhausted")?;
    Ok(Profile {
        version,
        country: country.to_owned(),
        company: company.to_owned(),
        pow_bits: TEST_PROFILE_POW,
        pow_nonce: nonce,
        ..Profile::default()
    }
    .sign(identity))
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let fixture = Fixture::new()?;
    let scenario = Scenario::from_args()?;
    let (mut server, address) = listen(scenario).await?;
    report_ready(&fixture, &address)?;
    serve(&mut server, &fixture, scenario).await
}

async fn listen(
    scenario: Scenario,
) -> Result<(
    Box<libp2p::Swarm<dyapp_p2p_net::Behaviour>>,
    libp2p::Multiaddr,
)> {
    let options = SwarmOptions {
        search: true,
        ..SwarmOptions::default()
    };
    let key = dyapp_p2p_net::generate_pow_keypair(TEST_NODE_POW)?;
    let mut server = Box::new(build_configured_swarm(key, options)?);
    server.listen_on(scenario.listen_address().parse()?)?;
    let address = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let SwarmEvent::NewListenAddr { address, .. } = server.select_next_some().await {
                break address;
            }
        }
    })
    .await?;
    // Android reaches the host loopback through the emulator router.
    let advertised = if matches!(scenario, Scenario::Android) {
        std::iter::once(Protocol::Ip4(Ipv4Addr::new(10, 0, 2, 2)))
            .chain(address.iter().skip(1))
            .collect()
    } else {
        address.clone()
    };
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

fn search_reply(
    fixture: &Fixture,
    scenario: Scenario,
    request: Option<search_request::Request>,
) -> Result<Option<SearchResponse>> {
    let empty = SearchResponse {
        status: Status::Ok.into(),
        ..SearchResponse::default()
    };
    let reply = match request {
        Some(search_request::Request::Query(query)) => match scenario {
            Scenario::Android | Scenario::Pages => fixture.query(&query)?,
            Scenario::Empty => empty,
            Scenario::Malformed => SearchResponse {
                next_cursor: Some(vec![1]),
                ..empty
            },
            Scenario::Timeout => return Ok(None),
        },
        Some(search_request::Request::Get(get)) => fixture.records(&get, scenario)?,
        _ => SearchResponse {
            status: Status::Unsupported.into(),
            ..SearchResponse::default()
        },
    };
    Ok(Some(reply))
}

fn request_stage(request: Option<&search_request::Request>) -> &'static str {
    match request {
        Some(search_request::Request::Query(query))
            if query.cursor.as_deref() == Some(CURSOR.as_slice()) =>
        {
            "continuation query"
        }
        Some(search_request::Request::Query(_)) => "initial query",
        Some(search_request::Request::Get(_)) => "record fetch",
        _ => "unknown request",
    }
}

async fn serve(
    server: &mut libp2p::Swarm<dyapp_p2p_net::Behaviour>,
    fixture: &Fixture,
    scenario: Scenario,
) -> Result<()> {
    // Retain the response channel so the native request reaches its timeout,
    // instead of completing immediately with a response-omission error.
    let mut silent_query = None;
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
                        request,
                        channel,
                        request_id,
                    },
                ..
            })) => {
                let stage = request_stage(request.request.as_ref());
                eprintln!("search fixture received {stage}: {request_id}");
                if let Some(response) = search_reply(fixture, scenario, request.request)? {
                    let queued = server
                        .behaviour_mut()
                        .search
                        .send_response(channel, response)
                        .is_ok();
                    eprintln!("search fixture response queued={queued}: {request_id}");
                } else {
                    eprintln!("search fixture held response: {request_id}");
                    let _ = silent_query.replace(channel);
                }
            }
            SwarmEvent::Behaviour(BehaviourEvent::Search(Event::ResponseSent {
                request_id,
                ..
            })) => eprintln!("search fixture sent response: {request_id}"),
            SwarmEvent::Behaviour(BehaviourEvent::Search(Event::InboundFailure {
                request_id,
                error,
                ..
            })) => eprintln!("search fixture inbound failure: {request_id}: {error}"),
            _ => {}
        }
    }
}
