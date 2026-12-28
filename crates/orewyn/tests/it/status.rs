//! The server list: what a client sees in the status state.

use crate::common;
use crate::common::clock::count_ticks;

use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::{PROTOCOL_VERSION, VERSION_NAME};

#[tokio::test]
async fn status_shows_motd_version_and_counts() {
    let instance = common::start("motd = \"Hello from orewyn\"\nmax-players = 7").await;
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let status = client.status().await.unwrap();
    assert_eq!(status["description"]["text"], "Hello from orewyn");
    assert_eq!(status["version"]["name"], VERSION_NAME);
    assert_eq!(status["version"]["protocol"], PROTOCOL_VERSION);
    assert_eq!(status["players"]["max"], 7);
    assert_eq!(status["players"]["online"], 0);
    assert!(status.get("favicon").is_none());
    instance.shutdown().await;
}

#[tokio::test]
async fn ping_is_echoed_then_the_connection_closes() {
    let instance = common::start("").await;
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    client.status().await.unwrap();
    assert_eq!(
        client.ping(0x0123_4567_89AB_CDEF).await.unwrap(),
        0x0123_4567_89AB_CDEF
    );
    assert!(client.is_closed().await);
    instance.shutdown().await;
}

#[tokio::test]
async fn status_answers_any_protocol_version() {
    let instance = common::start("").await;
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    client
        .handshake_as(
            5,
            orewyn::tools::testclient::protocol::generated::types::Intent::Status,
        )
        .await
        .unwrap();
    client
        .send_packet(
            &orewyn::tools::testclient::protocol::generated::status::serverbound::StatusRequest,
        )
        .await
        .unwrap();
    let response = client
        .recv_packet(
            "status",
            orewyn::tools::testclient::protocol::generated::status::Clientbound::decode,
        )
        .await
        .unwrap();
    assert_eq!(response.name(), "minecraft:status_response");
    instance.shutdown().await;
}

#[tokio::test]
async fn favicon_is_sent_as_a_data_url() {
    let dir = std::env::temp_dir().join(format!("orewyn-favicon-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("icon.png");
    std::fs::write(&path, png_64x64()).unwrap();
    let instance = common::start(&format!("favicon = {:?}", path.display().to_string())).await;
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let status = client.status().await.unwrap();
    let favicon = status["favicon"].as_str().unwrap();
    assert!(favicon.starts_with("data:image/png;base64,iVBORw0KGgo"));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_favicon_of_the_wrong_size_fails_at_start() {
    let dir = std::env::temp_dir().join(format!("orewyn-favicon-bad-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("icon.png");
    let mut png = png_64x64();
    png[19] = 32; // width 32
    std::fs::write(&path, png).unwrap();
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nfavicon = {:?}\n[worlds.\"orewyn:world\"]\n",
        path.display().to_string()
    );
    let config = orewyn::config::Config::from_toml(&text).unwrap();
    let err = orewyn::instance::Instance::start(&config)
        .await
        .inspect(count_ticks)
        .err()
        .unwrap();
    assert!(format!("{err:#}").contains("64x64"), "{err:#}");
}

#[tokio::test]
async fn shutdown_closes_open_connections() {
    let instance = common::start("").await;
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    client
        .handshake(orewyn::tools::testclient::protocol::generated::types::Intent::Status)
        .await
        .unwrap();
    instance.shutdown().await;
    assert!(client.is_closed().await);
}

/// The header of a 64x64 PNG: enough for the size check.
fn png_64x64() -> Vec<u8> {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    png.extend_from_slice(&64u32.to_be_bytes());
    png.extend_from_slice(&64u32.to_be_bytes());
    png.extend_from_slice(&[8, 6, 0, 0, 0]);
    png
}
