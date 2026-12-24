//! The links of a proxy or game instance
//! ([ADR i0264](../../docs/adr/i0264-instance-modes.md)). No message crosses
//! them yet.

mod game;
mod proxy;

use anyhow::{Context as _, bail};

use crate::config::{Cluster, Config, Member};
use crate::net::link::{Identity, InstanceName, Role, Version};

pub(super) use game::accept_proxies;
pub use proxy::Proxy;

/// The version of the messages on the links of this release.
const VERSION: Version = Version(1);

/// Stops a proxy config from starting a world.
pub(super) fn refuse_proxy(config: &Config) -> anyhow::Result<()> {
    if matches!(config.cluster, Cluster::Proxy { .. }) {
        bail!("`mode = \"proxy\"` runs no worlds: start a `Proxy`, not an `Instance`");
    }
    Ok(())
}

/// Stops what needs the Java protocol in a build that does not have it.
pub(super) fn refuse_without_java() -> anyhow::Result<()> {
    if !cfg!(feature = "java") {
        bail!("this build runs game instances only: set `mode = \"game\"`");
    }
    Ok(())
}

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
    Ok(identity)
}
