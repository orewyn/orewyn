//! A cluster CA with instances in a temporary folder.

#![allow(dead_code, reason = "each test file uses its own part of the helpers")]

use std::net::SocketAddr;

use orewyn::net::link::{
    Identity, InstanceName, Limits, Link, LinkError, Listener, Role, Version, certs, connect,
};
use tempfile::TempDir;

pub(crate) struct Cluster(pub TempDir);

impl Cluster {
    pub(crate) fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        assert!(certs::create_ca(dir.path()).unwrap());
        Self(dir)
    }

    pub(crate) fn identity(&self, name: &str, role: Role) -> Identity {
        let name: InstanceName = name.parse().unwrap();
        certs::issue(self.0.path(), &name, role, 1).unwrap();
        Identity::load(self.0.path(), &name).unwrap()
    }
}

pub(crate) async fn listener(identity: &Identity, version: u16, limits: Limits) -> Listener {
    let addr: SocketAddr = "127.0.0.1:0".parse().unwrap();
    Listener::bind(addr, identity, &[Role::Proxy], Version(version), limits)
        .await
        .unwrap()
}

/// Dials `listener` as `from`, expecting `to`; gives both results.
pub(crate) async fn open(
    listener: &Listener,
    from: &Identity,
    to: &Identity,
    version: u16,
    limits: Limits,
) -> (Result<Link, LinkError>, Result<Link, LinkError>) {
    let dial = connect(
        listener.local_addr().unwrap(),
        from,
        to.name(),
        to.role(),
        Version(version),
        limits,
    );
    let accept = async { listener.accept().await?.handshake().await };
    tokio::join!(dial, accept)
}
