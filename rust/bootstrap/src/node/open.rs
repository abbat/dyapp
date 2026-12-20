//! Opening a node from its config, for `dyappd` and the desktop app (ADR 0030).

use super::*;
use crate::config::transports;
use crate::media::MediaStore;
use crate::metrics::{self, listener};
use crate::search::SearchIndex;
use crate::{BootstrapStore, NodeConfig};

/// A node [`open`] made: listening and joining the network, not yet serving.
pub struct Opened {
    /// The node's peer ID.
    pub peer_id: PeerId,
    /// The request handler [`Opened::run`] serves with.
    pub service: Arc<Service>,
    swarm: Swarm<Behaviour>,
    // Held while the node runs, so a second node cannot open the same stores.
    _lock: fs::File,
}

impl Opened {
    /// Serves requests until the future is dropped; see [`run`].
    pub fn run(self) -> impl std::future::Future<Output = ()> + Send {
        let mut node = Box::new(self);
        async move { node.run_until(std::future::pending()).await }
    }

    /// Stops admitting requests once `stop` resolves. The caller retains the service
    /// and storage lock while shutting down the runtime and draining blocking workers.
    pub async fn run_until(&mut self, stop: impl std::future::Future<Output = ()>) {
        tokio::select! {
            biased;
            () = stop => {}
            () = Box::pin(super::run::serve(&mut self.swarm, &self.service)) => {}
        }
    }
}

/// Locks `config.storage`, reads the node key, opens the stores of the configured roles and the
/// metrics listener, listens on `config.listen` and dials the anchors and cached peers; seeds are
/// dialled by the first maintenance run of [`Opened::run`]. `config` must be validated, with its
/// secrets resolved. The metrics listener, if any, runs for the rest of the process.
///
/// # Errors
///
/// Returns an error if storage locking, key loading, network binding, metrics binding,
/// protocol/filter setup, swarm or store initialization fails, an address is invalid,
/// or no configured listen address can be opened.
pub async fn open(config: NodeConfig) -> anyhow::Result<Opened> {
    let lock = config.storage.lock()?;
    let keypair = config.node_key()?;
    config.bind_network()?;
    let scrapes = match config.metrics.addresses() {
        addresses if addresses.is_empty() => None,
        addresses => Some(listener::bind(&addresses).await?),
    };
    let deny_signer = config
        .network
        .share_deny_list
        .then(|| crate::deny::signer(&keypair))
        .flatten();
    let store = open_stores(&config)?;
    let wire = Arc::new(dyapp_p2p_net::WireBytes::default());
    let protocols = Arc::new(dyapp_p2p_net::Protocols::new(&config.network.name)?);
    let dial_filter = config.network.dial_filter()?;
    let swarm = open_swarm(
        &config,
        keypair,
        wire.clone(),
        protocols.clone(),
        dial_filter.clone(),
    )?;
    let peer_id = *swarm.local_peer_id();
    let service = Arc::new(build_service(
        config,
        store,
        wire,
        protocols,
        dial_filter,
        deny_signer,
    )?);
    if let Some(scrapes) = scrapes {
        metrics::spawn_snapshots(&service);
        tokio::spawn(listener::serve(scrapes, service.clone()));
    }
    Ok(Opened {
        peer_id,
        service,
        swarm,
        _lock: lock,
    })
}

fn startup_stage(stage: &str) {
    tracing::info!("{stage}");
}

fn open_stores(config: &NodeConfig) -> anyhow::Result<BootstrapStore> {
    startup_stage("opening bootstrap stores");
    Ok(BootstrapStore::open(
        &config.storage.profiles_path(),
        &config.storage.messages_path(),
    )?)
}

fn open_swarm(
    config: &NodeConfig,
    keypair: Keypair,
    wire: Arc<dyapp_p2p_net::WireBytes>,
    protocols: Arc<dyapp_p2p_net::Protocols>,
    dial_filter: dyapp_p2p_net::DialFilter,
) -> anyhow::Result<Swarm<Behaviour>> {
    startup_stage("initializing bootstrap network");
    let mut swarm = swarm_with_protocols(
        keypair,
        &config.limits,
        &config.roles,
        wire,
        protocols,
        config.network.guard_dials,
        dial_filter,
        config.relay_hop(),
    )?;
    startup_stage("binding bootstrap listeners");
    listen(&mut swarm, &config.listen)?;
    connect(&mut swarm, config)?;
    tracing::info!(roles = ?config.roles, "node started");
    Ok(swarm)
}

// A host without IPv6 cannot open [::]; the node runs on whatever does open.
pub(super) fn listen(swarm: &mut Swarm<Behaviour>, addresses: &[String]) -> anyhow::Result<()> {
    let mut listening: usize = 0;
    for address in addresses {
        for address in transports(address)? {
            if swarm.listen_on(address.clone()).is_ok() {
                listening = listening.saturating_add(1);
            } else {
                tracing::warn!("not listening");
            }
        }
    }
    anyhow::ensure!(listening > 0, "listen: no address could be opened");
    Ok(())
}

pub(super) fn connect(swarm: &mut Swarm<Behaviour>, config: &NodeConfig) -> anyhow::Result<()> {
    for address in &config.external {
        for address in transports(address)? {
            swarm.add_external_address(address);
        }
    }
    // Anchors are dialled first and the cache fills the routing table.
    for anchor in cached_peers(&config.storage.anchors_path()) {
        if swarm.dial(anchor.clone()).is_err() {
            tracing::warn!("anchor not dialed");
        }
    }
    let cached = cached_peers(&config.storage.peers_path());
    dyapp_p2p_net::join(swarm, &[], &cached);
    Ok(())
}

fn build_service(
    config: NodeConfig,
    store: BootstrapStore,
    wire: Arc<dyapp_p2p_net::WireBytes>,
    protocols: Arc<dyapp_p2p_net::Protocols>,
    dial_filter: dyapp_p2p_net::DialFilter,
    deny_signer: Option<dyapp_identity::Identity>,
) -> anyhow::Result<Service> {
    let media = config
        .roles
        .contains(&Role::Media)
        .then(|| MediaStore::open(&config.storage.dir))
        .transpose()?;
    let mut service = Service::new(store, config)?;
    service.wire = wire;
    service.dial_filter = dial_filter;
    service.protocols = protocols;
    service.media = media;
    service.search = open_search(&service.config)?;
    service.deny_signer = deny_signer;
    startup_stage("bootstrap service initialized");
    Ok(service)
}

fn open_search(config: &NodeConfig) -> anyhow::Result<Option<Arc<SearchIndex>>> {
    if !config.roles.contains(&Role::Search) {
        return Ok(None);
    }
    let index = SearchIndex::open(&config.storage.search_path(), &config.search)?;
    Ok(Some(Arc::new(index)))
}
