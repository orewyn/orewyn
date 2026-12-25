//! A load balancer in front of the proxies of a test cluster.

#![allow(clippy::unwrap_used, reason = "tests")]

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use tokio::net::{TcpListener, TcpStream};

/// The load balancer of the guide: a connection goes to the first proxy that
/// takes it.
pub(super) type Proxies = Arc<Mutex<[Option<SocketAddr>; 2]>>;

pub(super) async fn balancer(proxies: Proxies) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let (mut client, _) = listener.accept().await.unwrap();
            let up = *proxies.lock().unwrap();
            tokio::spawn(async move {
                for proxy in up.into_iter().flatten() {
                    if let Ok(mut proxy) = TcpStream::connect(proxy).await {
                        let _ = tokio::io::copy_bidirectional(&mut client, &mut proxy).await;
                        return;
                    }
                }
            });
        }
    });
    address
}
