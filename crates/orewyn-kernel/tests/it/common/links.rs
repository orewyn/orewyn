//! Helpers for the edge side of a kernel test: requests, joins and waiting.

use std::net::{IpAddr, Ipv4Addr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use orewyn_contracts::contracts::Handle;
use orewyn_kernel::Kernel;
use orewyn_model::model::{
    ConnectionInfo, EdgeLink, PlayerProfile, StatusDecision, StatusRequest, StatusView, Text,
};
use uuid::Uuid;

pub fn view() -> StatusView {
    StatusView {
        motd: Text::plain("default"),
        version_name: "v".to_owned(),
        protocol: 1,
        online: 0,
        max: 20,
        sample: Vec::new(),
        favicon: None,
    }
}

pub fn request() -> StatusRequest {
    StatusRequest {
        connection: ConnectionInfo {
            protocol: 1,
            host: "localhost".to_owned(),
            port: 25565,
            remote_ip: IpAddr::V4(Ipv4Addr::LOCALHOST),
            client: orewyn_model::model::ClientInfo::default(),
            operator: 0,
        },
        online: 0,
        defaults: view(),
    }
}

pub fn join(link: &EdgeLink, name: &str) -> Uuid {
    join_rx(link, name).0
}

pub fn join_rx(
    link: &EdgeLink,
    name: &str,
) -> (
    Uuid,
    tokio::sync::mpsc::Receiver<orewyn_model::model::PlayerCommand>,
) {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let uuid = Uuid::from_u128(u128::from(NEXT.fetch_add(1, Ordering::Relaxed)));
    let rx = link.joined(
        PlayerProfile {
            uuid,
            name: name.to_owned(),
        },
        request().connection,
    );
    (uuid, rx)
}

pub async fn ping(link: &EdgeLink) -> StatusDecision {
    link.status(request()).await
}

pub fn motd(text: &str) -> StatusDecision {
    StatusDecision {
        motd: Some(Text::plain(text)),
        ..StatusDecision::default()
    }
}

/// The rows of the plugin's first query, shared with the test.
pub type Seen = Arc<Mutex<Vec<Vec<u8>>>>;

pub fn handle_of(bytes: &[u8]) -> Vec<Handle> {
    bytes
        .as_chunks::<8>()
        .0
        .iter()
        .map(|c| Handle::from_bytes(*c))
        .collect()
}

/// Waits until `f` is true, for at most five seconds.
pub async fn until(mut f: impl FnMut() -> bool) {
    for _ in 0..1000 {
        if f() {
            return;
        }
        orewyn_model::clock::sleep(Duration::from_millis(5)).await;
    }
    panic!("the condition never became true");
}

/// Waits until the kernel has begun `more` ticks. With two, it has taken and run all that was
/// sent before.
pub async fn ticks_pass(kernel: &Kernel, more: u64) {
    let stats = kernel.stats();
    let to = stats.ticks() + more;
    until(|| stats.ticks() >= to).await;
}
