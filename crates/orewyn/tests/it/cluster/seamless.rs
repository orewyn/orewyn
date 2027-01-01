//! A proxy plugin moves a player between game instances with no loading
//! screen ([ADR-3215](../../../../docs/adr/ADR-3215-seamless-switches.md)).

use crate::common::scene;
use std::time::Duration;

use orewyn::protocol::Packet;
use orewyn::protocol::generated::play::clientbound::Login;
use orewyn::tools::testclient::{Seen, TestClient};

use super::messages::{WAIT, games_with, linked_games, start_proxy};
use super::play::join;
use super::switch::{MARK, ask, has_mark, switch};
use crate::common;
use common::lists::{Lists, offline, run};
use common::packages::package_of;
use common::worlds::until;

/// A plugin of the proxy takes the loading screen away from a move: the
/// client stays in play, and without one the move shows it.
#[tokio::test(flavor = "multi_thread")]
async fn a_proxy_plugin_moves_a_player_without_a_loading_screen() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("switch-seamless");
    let extra = offline(&ops, "");
    let package = package_of("orewyn_test_route");
    let plugins = format!(
        "plugins = {{ dir = {:?}, cache-dir = \"\", approve-all-permissions = true }}\n",
        package.path.display().to_string()
    );
    // `game-4` has a world of another dimension type.
    let nether = "type = \"minecraft:the_nether\"\n";
    let first = offline(&ops, &scene::line());
    let games = [(&*first, ""), (&extra, ""), (&extra, ""), (&extra, nether)];
    let (games, addresses) = games_with(dir.path(), &games).await;
    let proxy = {
        let extra = format!("{}{plugins}", ops.toml());
        start_proxy(dir.path(), "proxy-1", &addresses, &extra).await
    };
    linked_games(&proxy, games.len()).await;
    let mut ann = join(proxy.local_addr(), "Ann").await;
    assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    let (x, y, z) = MARK;
    run(
        &mut ann,
        &format!("scene fill orewyn:world {x} {y} {z} {x} {y} {z} minecraft:stone"),
    )
    .await;
    assert!(has_mark(&ann));

    // To `game-2`, which the plugin moves seamlessly.
    ann.take_recording();
    ann.record();
    let placed = std::cell::Cell::new(None);
    ask(&mut ann, "instance game-2", |seen| {
        assert_ne!(*seen, Seen::Reconfigure, "the client was configured again");
        if let Seen::Teleport { id, position, .. } = seen {
            placed.set(Some((*id, *position)));
        }
        placed.get().is_some()
    })
    .await;
    let (id, position) = placed.get().unwrap();
    ann.confirm_teleport(id, position).await.unwrap();
    let started = common::clock::now();
    while has_mark(&ann) {
        let got = ann.next_seen(Duration::from_millis(200)).await.unwrap();
        assert!(!matches!(
            got,
            Some(Seen::Reconfigure | Seen::Respawn { .. })
        ));
        assert!(
            common::clock::since(started) < WAIT,
            "a block of the old instance is left"
        );
    }
    let joins = ann.take_recording().into_iter();
    let joins = joins.filter(|p| p.payload.first() == u8::try_from(Login::ID).ok().as_ref());
    assert_eq!(joins.count(), 0, "a join packet shows a loading screen");
    ann.say("from game-2").await.unwrap();
    let heard = |got: &[Seen]| format!("{got:?}").contains("from game-2");
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    assert!(heard(&until(&mut ann, read, heard).await));

    // Back, where the plugin says nothing, and on to where it fails.
    switch(&mut ann, "instance game-1").await;
    assert!(has_mark(&ann));
    switch(&mut ann, "instance game-3").await;
    assert!(!has_mark(&ann));

    // To another dimension type the client loads the world, unless the
    // plugin goes on whatever differs.
    ask(&mut ann, "instance game-4", |seen| {
        assert_ne!(*seen, Seen::Reconfigure, "the client was configured again");
        matches!(seen, Seen::Respawn { .. })
    })
    .await;
    switch(&mut ann, "instance game-1").await;
    ask(&mut ann, "instance game-4", |seen| {
        let screen = matches!(seen, Seen::Reconfigure | Seen::Respawn { .. });
        assert!(!screen, "a loading screen");
        matches!(seen, Seen::Teleport { .. })
    })
    .await;

    proxy.shutdown().await;
    for game in games {
        game.shutdown().await;
    }
}
