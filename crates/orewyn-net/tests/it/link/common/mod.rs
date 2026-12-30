//! A cluster CA with instances in a temporary folder.

#![allow(dead_code, reason = "each test file uses its own part of the helpers")]

use orewyn_model::clock::SystemClock;
use std::net::SocketAddr;

use orewyn_net::link::{
    Identity, InstanceName, Limits, Link, LinkError, Listener, Role, Version, Versions, certs,
    connect,
};
use tempfile::TempDir;

pub(crate) struct Cluster(pub TempDir);

impl Cluster {
    pub(crate) fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        assert!(certs::create_ca(dir.path(), &SystemClock).unwrap());
        Self(dir)
    }

    pub(crate) fn identity(&self, name: &str, role: Role) -> Identity {
        let name: InstanceName = name.parse().unwrap();
        certs::issue(self.0.path(), &name, role, 1, &SystemClock).unwrap();
        Identity::load(self.0.path(), &name).unwrap()
    }
}

/// The range of an instance of `current` that also speaks the one before.
pub(crate) fn speaking(current: u16) -> Versions {
    range(current.saturating_sub(1), current)
}

/// The range from `oldest` to `current`.
pub(crate) fn range(oldest: u16, current: u16) -> Versions {
    Versions {
        oldest: Version(oldest),
        current: Version(current),
    }
}

pub(crate) async fn listener(identity: &Identity, versions: Versions, limits: Limits) -> Listener {
    let addr: SocketAddr = "127.0.0.1:0".parse().unwrap();
    Listener::bind(addr, identity, &[Role::Proxy], versions, limits)
        .await
        .unwrap()
}

/// Dials `listener` as `from`, expecting `to`; gives both results.
pub(crate) async fn open(
    listener: &Listener,
    from: &Identity,
    to: &Identity,
    versions: Versions,
    limits: Limits,
) -> (Result<Link, LinkError>, Result<Link, LinkError>) {
    let dial = connect(
        listener.local_addr().unwrap(),
        from,
        to.name(),
        to.role(),
        versions,
        limits,
    );
    let accept = async { listener.accept().await?.handshake().await };
    tokio::join!(dial, accept)
}
