//! System resolver configuration and debug-only Android DNS probes.

fn empty() -> (libp2p::dns::ResolverConfig, libp2p::dns::ResolverOpts) {
    let none = libp2p::dns::ResolverConfig::from_parts(None, vec![], vec![]);
    (none, libp2p::dns::ResolverOpts::default())
}

pub(crate) fn system() -> (libp2p::dns::ResolverConfig, libp2p::dns::ResolverOpts) {
    // Android without an active network, or a host without /etc/resolv.conf: no name servers, so
    // IP addresses still dial and host names fail in this swarm.
    hickory_resolver::system_conf::read_system_conf().unwrap_or_else(|error| {
        tracing::warn!(%error, "no system DNS configuration: host names will not resolve");
        empty()
    })
}

#[cfg(debug_assertions)]
fn lookup(name_server: &str, hostname: &str, expected: &str) -> anyhow::Result<()> {
    use hickory_resolver::config::{ConnectionConfig, NameServerConfig, ResolverConfig};
    use hickory_resolver::net::runtime::TokioRuntimeProvider;
    use hickory_resolver::Resolver;
    use std::net::{IpAddr, SocketAddr};
    use std::time::Duration;

    let name_server: SocketAddr = name_server.parse()?;
    let expected: IpAddr = expected.parse()?;
    let mut connection = ConnectionConfig::udp();
    connection.port = name_server.port();
    let config = ResolverConfig::from_name_servers(vec![NameServerConfig::new(
        name_server.ip(),
        true,
        vec![connection],
    )]);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let resolver =
        Resolver::builder_with_config(config, TokioRuntimeProvider::default()).build()?;
    let lookup = runtime.block_on(async {
        tokio::time::timeout(Duration::from_secs(5), resolver.lookup_ip(hostname)).await
    })??;
    anyhow::ensure!(
        lookup.iter().any(|address| address == expected),
        "controlled DNS returned no expected address"
    );
    Ok(())
}

/// Exercise controlled or unavailable DNS with a real lookup and literal TCP connection.
///
/// # Errors
/// Returns invalid address, resolver, runtime, lookup timeout or TCP connection errors.
#[cfg(debug_assertions)]
pub fn debug_dns_probe(
    name_server: Option<&str>,
    hostname: &str,
    expected: &str,
    literal: &str,
) -> anyhow::Result<String> {
    use std::net::{SocketAddr, TcpStream};
    use std::time::Duration;

    let literal: SocketAddr = literal.parse()?;
    if let Some(name_server) = name_server {
        lookup(name_server, hostname, expected)?;
    } else {
        let (config, _) = empty();
        anyhow::ensure!(
            config.name_servers().is_empty(),
            "unavailable DNS fallback unexpectedly has a name server"
        );
    }
    TcpStream::connect_timeout(&literal, Duration::from_secs(5))?;
    Ok(format!("literal={literal}"))
}
