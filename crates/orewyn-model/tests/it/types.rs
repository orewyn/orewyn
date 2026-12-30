//! The neutral types: decisions on top of defaults, the icon check and the channels.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn_model::clock::{Clock as _, SystemClock, sleep};
use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

use orewyn_model::model::{
    ConnectionInfo, LoginDecision, LoginRequest, PlayerProfile, PngError, StatusDecision,
    StatusRequest, StatusView, Text, check_png_64x64, edge_channel,
};

fn view() -> StatusView {
    StatusView {
        motd: Text::plain("default"),
        version_name: "v".to_owned(),
        protocol: 1,
        online: 2,
        max: 3,
        sample: Vec::new(),
        favicon: None,
    }
}

fn request() -> StatusRequest {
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

#[test]
fn a_decided_field_replaces_its_default_and_the_rest_stay() {
    let decision = StatusDecision {
        max: Some(99),
        motd: Some(Text::plain("new")),
        ..StatusDecision::default()
    };
    let v = view().decided(decision);
    assert_eq!(v.max, 99);
    assert_eq!(v.motd.to_plain(), "new");
    assert_eq!((v.online, v.protocol), (2, 1));
}

#[test]
fn the_icon_check_names_its_reason() {
    assert_eq!(check_png_64x64(b"nope"), Err(PngError::NotPng));
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    png.extend_from_slice(&32u32.to_be_bytes());
    png.extend_from_slice(&64u32.to_be_bytes());
    assert_eq!(
        check_png_64x64(&png),
        Err(PngError::WrongSize {
            width: 32,
            height: 64
        })
    );
}

#[tokio::test]
async fn a_full_status_queue_answers_with_no_decisions_at_once() {
    let (link, _events) = edge_channel(4, 1, Duration::from_secs(5));
    let first = tokio::spawn({
        let link = link.clone();
        async move { link.status(request()).await }
    });
    sleep(Duration::from_millis(50)).await;
    let started = SystemClock.now();
    assert_eq!(link.status(request()).await, StatusDecision::default());
    assert!(SystemClock.since(started) < Duration::from_secs(1));
    first.abort();
}

#[tokio::test]
async fn a_slow_kernel_gets_no_more_than_the_wait() {
    let (link, _events) = edge_channel(4, 4, Duration::from_millis(20));
    let started = SystemClock.now();
    assert_eq!(link.status(request()).await, StatusDecision::default());
    assert!(SystemClock.since(started) < Duration::from_secs(1));
}

/// A tick that is late by more than the status wait must not refuse a login.
#[tokio::test]
async fn a_login_outlasts_the_status_wait() {
    let (link, events) = edge_channel(4, 4, Duration::from_millis(20));
    let login = tokio::spawn(async move {
        link.login(LoginRequest {
            profile: PlayerProfile {
                uuid: uuid::Uuid::from_u128(1),
                name: "Alex".to_owned(),
            },
            connection: request().connection,
            cookies: Vec::new(),
        })
        .await
    });
    sleep(Duration::from_millis(200)).await;
    for event in events.drain_login(1) {
        let _ = event.reply.send(LoginDecision::Allow);
    }
    assert_eq!(login.await.unwrap(), LoginDecision::Allow);
}
