//! A player who joins before the instance has read the services' keys
//! (orewyn/orewyn#2922).

use std::time::Duration;

use orewyn::tools::testclient::{ChatKind, StubSessionService};

use super::{ANN, line, lines, online, signer};
use crate::common;

#[tokio::test]
async fn a_session_announced_before_the_keys_are_read_is_announced_again() {
    let stub = StubSessionService::start().await.unwrap();
    stub.delay_keys(Duration::from_secs(3));
    let instance = common::start(&online(&stub)).await;
    let mut ann = signer(&instance, &stub, ("Ann", ANN)).await;
    ann.say("hi").await.unwrap();
    let expected = [line(ChatKind::Signed, "<Ann> hi", Some(ANN))];
    assert_eq!(lines(&mut ann, 1).await, expected);
    instance.shutdown().await;
}
