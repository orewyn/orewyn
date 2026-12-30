//! The links of a proxy, game or service instance
//! ([ADR-0290](../../docs/adr/ADR-0290-instance-modes.md)). The messages on them
//! are in [`protocol`].

mod calls;
mod chat;
mod game;
mod outbox;
mod players;
mod plugins;
pub mod protocol;
mod proxy;
mod service;
mod shared_lists;

use std::time::Duration;

use anyhow::{Context as _, bail};

use crate::config::{Cluster, Config, Member};
use crate::net::link::{Identity, InstanceName, Limits, Link, Role, Version, Versions, connect};

pub(super) use calls::Calls;
pub(super) use game::{Drain, accept_proxies};
pub use outbox::{Delivery, Outbox};
pub(in crate::instance) use players::PlayerHolds;
pub use proxy::Proxy;
pub use service::{Claim, Service, ServiceStorage, WriteId, open_service_storage};
pub(super) use service::{ServiceEnd, ServiceLink};

/// Stops the config of an instance with no worlds from starting one.
pub(super) fn refuse_without_worlds(config: &Config) -> anyhow::Result<()> {
    match config.cluster {
        Cluster::Proxy { .. } => {
            bail!("`mode = \"proxy\"` runs no worlds: start a `Proxy`, not an `Instance`")
        }
        Cluster::Service { .. } => {
            bail!("`mode = \"service\"` runs no worlds: start a `Service`, not an `Instance`")
        }
        Cluster::Standalone | Cluster::Game { .. } => Ok(()),
    }
}

/// Stops what needs the Java protocol in a build that does not have it.
pub(super) fn refuse_without_java() -> anyhow::Result<()> {
    if !cfg!(feature = "java") {
        bail!("this build runs no players: set `mode = \"game\"` or `\"service\"`");
    }
    Ok(())
}

/// How often a running instance reads `crl.pem` again.
const REREAD_REVOCATIONS: Duration = Duration::from_secs(5);

/// Loads the certificate of `member`, which must be for `role`.
fn identity(member: &Member, role: Role) -> anyhow::Result<Identity> {
    let name: InstanceName = member.name.parse().context("cluster.name")?;
    let identity = Identity::load(&member.certificates, &name)?;
    if identity.role() != role {
        bail!(
            "the certificate of {name} is for a {} instance, not a {} instance",
            identity.role().as_str(),
            role.as_str()
        );
    }
    tokio::spawn(identity.follow_revocations(REREAD_REVOCATIONS));
    Ok(identity)
}

/// The versions of the link messages that `member` speaks.
fn versions_of(member: &Member) -> Versions {
    let release = Versions {
        oldest: protocol::OLDEST,
        current: protocol::VERSION,
    };
    // A stand-in for an instance of another release speaks that one only.
    member
        .link_version
        .map_or(release, |v| Versions::only(Version(v)))
}

/// Resolves the address and opens the link to `name`, to the first address that answers.
async fn dial(
    identity: &Identity,
    name: &InstanceName,
    role: Role,
    address: &str,
    versions: Versions,
) -> anyhow::Result<Link> {
    let limits = Limits::default();
    let mut last = None;
    let addresses: Vec<_> = tokio::net::lookup_host(address).await?.collect();
    for addr in addresses {
        match connect(addr, identity, name, role, versions, limits).await {
            Ok(link) => return Ok(link),
            Err(e) => last = Some(e),
        }
    }
    match last {
        Some(e) => Err(e.into()),
        None => bail!("{address} names no address"),
    }
}
