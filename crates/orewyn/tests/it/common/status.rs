//! The server list entry, seen by a test client.

use std::time::Duration;

use orewyn::tools::testclient::TestClient;

/// Asks for the status until it counts `players` online: the instance has then seen who came
/// or left.
pub async fn online(instance: &orewyn::instance::Instance, players: u64) {
    let deadline = tokio::time::Instant::now() + super::movement::PATIENCE;
    loop {
        let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
        let status = client.status().await.unwrap();
        if status["players"]["online"] == players {
            return;
        }
        assert!(tokio::time::Instant::now() < deadline, "{status}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// The MOTD of one status request.
pub async fn motd(instance: &orewyn::instance::Instance) -> String {
    let mut c = TestClient::connect(instance.local_addr()).await.unwrap();
    c.status().await.unwrap()["description"]["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Asks for the status until the MOTD contains `part`, and returns the MOTD.
pub async fn wait_for(instance: &orewyn::instance::Instance, part: &str) -> String {
    let mut last = String::new();
    for _ in 0..50 {
        last = motd(instance).await;
        if last.contains(part) {
            return last;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the MOTD never had `{part}`; last was `{last}`");
}
