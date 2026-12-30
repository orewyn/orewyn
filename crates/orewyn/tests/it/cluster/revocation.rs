//! A running cluster takes a revocation list without a restart
//! ([ADR-3275](../../../../docs/adr/ADR-3275-a-cluster-revocation-list.md)).

use crate::common::answers::heard;
use orewyn::clock::SystemClock;
use orewyn::net::link::certs;

use super::messages::cluster;
use super::play::join;

#[tokio::test(flavor = "multi_thread")]
async fn a_revoked_proxy_loses_the_game_instance_that_its_player_is_on() {
    let dir = tempfile::tempdir().unwrap();
    let (game, proxy, _edge) = cluster(dir.path(), "online-mode = false\n").await;
    let mut ann = join(proxy.local_addr(), "Ann").await;

    // The game instance reads the list that this writes into its folder.
    certs::revoke(dir.path(), &"proxy-1".parse().unwrap(), &SystemClock).unwrap();

    heard(&mut ann, "is gone").await;
    proxy.shutdown().await;
    game.shutdown().await;
}
