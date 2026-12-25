//! A link without a valid certificate of this cluster is refused.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests")]

use crate::link::common;

use std::sync::Arc;

use common::{Cluster, listener, open, speaking};
use orewyn::net::link::{InstanceName, Limits, LinkError, Listener, Role, certs};
use rustls::pki_types::pem::PemObject as _;
use rustls::pki_types::{CertificateDer, ServerName};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;

/// Accepts one connection and expects the handshake to fail.
async fn refuses(listener: &Listener) -> LinkError {
    match listener.accept().await.unwrap().handshake().await {
        Ok(_) => panic!("the listener opened a link"),
        Err(e) => e,
    }
}

#[tokio::test]
async fn a_certificate_of_another_cluster_is_refused() {
    let (ours, theirs) = (Cluster::new(), Cluster::new());
    let game = ours.identity("game-1", Role::Game);
    let stranger = theirs.identity("proxy-1", Role::Proxy);
    let listener = listener(&game, speaking(1), Limits::default()).await;
    let (dialed, accepted) =
        open(&listener, &stranger, &game, speaking(1), Limits::default()).await;
    assert!(matches!(dialed, Err(LinkError::Io(_))));
    assert!(matches!(accepted, Err(LinkError::Io(_))));
}

#[tokio::test]
async fn a_client_without_a_certificate_and_plain_tcp_are_refused() {
    let cluster = Cluster::new();
    let game = cluster.identity("game-1", Role::Game);
    let listener = listener(&game, speaking(1), Limits::default()).await;
    let addr = listener.local_addr().unwrap();

    let ca = CertificateDer::from_pem_file(cluster.0.path().join("ca.pem")).unwrap();
    let mut roots = rustls::RootCertStore::empty();
    roots.add(ca).unwrap();
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let client = async {
        let tcp = TcpStream::connect(addr).await.unwrap();
        let name = ServerName::try_from("game-1.game.orewyn").unwrap();
        let connector = tokio_rustls::TlsConnector::from(Arc::new(config));
        // TLS 1.3 tells the client of the refusal at its first read.
        let mut tls = connector.connect(name, tcp).await.unwrap();
        let _ = tls.write_all(b"\0\0\0\x07OREW\x01\0\x01").await;
        assert!(tls.read(&mut [0; 16]).await.is_err());
    };
    let ((), refusal) = tokio::join!(client, refuses(&listener));
    assert!(matches!(refusal, LinkError::Io(_)), "{refusal}");

    let plain = async {
        let mut tcp = TcpStream::connect(addr).await.unwrap();
        tcp.write_all(b"\0\0\0\x07OREW\x01\0\x01").await.unwrap();
        let mut answer = Vec::new();
        let _ = tcp.read_to_end(&mut answer).await;
        assert!(!answer.windows(4).any(|w| w == b"OREW"));
    };
    let ((), refusal) = tokio::join!(plain, refuses(&listener));
    assert!(matches!(refusal, LinkError::Io(_)), "{refusal}");
}

#[tokio::test]
async fn only_accepted_roles_and_the_expected_instance_link() {
    let cluster = Cluster::new();
    let game = cluster.identity("game-1", Role::Game);
    let other = cluster.identity("game-2", Role::Game);
    let proxy = cluster.identity("proxy-1", Role::Proxy);
    let listener = listener(&game, speaking(1), Limits::default()).await;

    let (dialed, accepted) = open(&listener, &other, &game, speaking(1), Limits::default()).await;
    assert!(matches!(accepted, Err(LinkError::PeerRefused(_))));
    assert!(dialed.is_err());

    // The dialer asked for game-2 and reached game-1.
    let (dialed, accepted) = open(&listener, &proxy, &other, speaking(1), Limits::default()).await;
    assert!(matches!(dialed, Err(LinkError::Io(_))));
    assert!(accepted.is_err());

    let (dialed, accepted) = open(&listener, &proxy, &game, speaking(1), Limits::default()).await;
    let (dialed, accepted) = (dialed.unwrap(), accepted.unwrap());
    assert_eq!(dialed.peer().name, *game.name());
    assert_eq!(dialed.peer().role, Role::Game);
    assert_eq!(accepted.peer().name, *proxy.name());
    assert_eq!(accepted.peer().role, Role::Proxy);
}

#[test]
fn keys_are_owner_only_and_nothing_is_overwritten() {
    let cluster = Cluster::new();
    let name: InstanceName = "proxy-1".parse().unwrap();
    cluster.identity("proxy-1", Role::Proxy);
    let dir = cluster.0.path();
    let ca = std::fs::read(dir.join("ca.key")).unwrap();
    assert!(!certs::create_ca(dir).unwrap());
    assert!(certs::issue(dir, &name, Role::Game, 1).is_err());
    assert!(certs::issue(dir, &"ca".parse().unwrap(), Role::Game, 1).is_err());
    assert_eq!(std::fs::read(dir.join("ca.key")).unwrap(), ca);
    #[cfg(unix)]
    for key in ["ca.key", "proxy-1.key"] {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(dir.join(key)).unwrap().permissions();
        assert_eq!(mode.mode() & 0o777, 0o600, "{key}");
    }
    for bad in ["", "-a", "a.b", "A", &"a".repeat(64)] {
        assert!(bad.parse::<InstanceName>().is_err(), "{bad}");
    }
}
