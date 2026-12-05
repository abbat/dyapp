use super::Service;
use crate::maintenance::RebuildBudget;
use crate::rate_limit::{Memory, PeerRateLimiter, Reputation, Traffic};
use crate::{clock::Clock, BootstrapStore, NodeConfig};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

impl Service {
    /// A service over `store` with every limit from `config`, no other role store and no deny list.
    ///
    /// # Errors
    ///
    /// Returns an error if the operating system cannot provide random keys.
    pub fn new(store: BootstrapStore, config: NodeConfig) -> crate::Result<Self> {
        Self::with_clock(store, config, Clock::system())
    }

    /// [`Service::new`] reading time from `clock`.
    ///
    /// # Errors
    ///
    /// Returns an error if the operating system cannot provide random keys.
    #[expect(
        clippy::too_many_lines,
        reason = "one explicit initializer per independent persisted abuse budget"
    )]
    pub fn with_clock(
        store: BootstrapStore,
        config: NodeConfig,
        clock: Clock,
    ) -> crate::Result<Self> {
        let l = &config.limits;
        let ban = Duration::from_secs(u64::from(l.ban_minutes) * 60);
        let abuse = crate::rate_limit::AbuseStore::open(&config.storage.dir)?;
        Ok(Self {
            store,
            media: None,
            search: None,
            search_peers: Mutex::default(),
            pow: Arc::default(),
            search_sync: Traffic::persistent(
                u64::from(config.maintenance.io_mb_per_s) << 20,
                clock.clone(),
                &abuse,
                "search_sync",
            )?,
            puzzle: crate::puzzle::Puzzle::new(
                config.search.puzzle_wait_ms,
                config.search.max_puzzle_bits,
                clock.instant(),
            )?,
            rate_limiter: PeerRateLimiter::persistent(
                l.requests_per_second,
                clock.clone(),
                &abuse,
                "requests",
            )?,
            media_peers: PeerRateLimiter::persistent(
                l.media_requests_per_second,
                clock.clone(),
                &abuse,
                "media_requests",
            )?,
            media_bytes: PeerRateLimiter::persistent(
                u32::try_from(l.bytes_per_second).unwrap_or(u32::MAX).max(1),
                clock.clone(),
                &abuse,
                "media_bytes",
            )?,
            groups: PeerRateLimiter::persistent(
                l.ip_group_requests_per_second,
                clock.clone(),
                &abuse,
                "ip_groups",
            )?,
            // Saturates for an unvalidated config, such as the fuzz node's unlimited one.
            coarse_groups: PeerRateLimiter::persistent(
                l.ip_group_requests_per_second.saturating_mul(10),
                clock.clone(),
                &abuse,
                "coarse_ip_groups",
            )?,
            senders: PeerRateLimiter::persistent(
                l.sender_puts_per_second,
                clock.clone(),
                &abuse,
                "senders",
            )?,
            reputation: Reputation::persistent(l.strikes_to_ban, ban, clock.clone(), &abuse)?,
            traffic: Traffic::persistent(l.bytes_per_second, clock.clone(), &abuse, "traffic")?,
            wire: Arc::default(),
            dial_filter: dyapp_p2p_net::DialFilter::default(),
            protocols: Arc::new(dyapp_p2p_net::Protocols::public()),
            memory: Memory::new(l.max_memory_mb.saturating_mul(1 << 20)),
            rebuild_budget: RebuildBudget::with_clock(
                config.maintenance.io_mb_per_s,
                clock.clone(),
            ),
            config,
            deny: RwLock::default(),
            deny_signer: None,
            shared_deny: RwLock::default(),
            tripped: Default::default(),
            refused: Default::default(),
            reported: Default::default(),
            metrics: crate::metrics::Metrics::default(),
            salt: crate::random()?,
            clock,
        })
    }
}
