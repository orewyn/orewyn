//! A plugin of a game instance sets the view distance of a player of a proxy
//! ([ADR-3738](../../../../docs/adr/ADR-3738-a-plugin-sets-one-player-s-view-distance.md)).

use std::fmt::Write;

use super::messages::cluster_with;
use super::play::join;
use crate::common::chunk_views::holds;
use crate::common::clients::only;
use crate::common::lists::{Lists, offline};
use crate::common::plugins::Dir;

/// The plugin of `dir` as top level keys, as a game instance of a cluster takes them.
fn dotted(dir: &Dir) -> String {
    let mut out = format!(
        "plugins.dir = '{}'\nplugins.cache-dir = \"\"\n",
        dir.path.display()
    );
    let mut table = "";
    let tables = dir.plugin_tables();
    for line in tables.lines() {
        match line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            Some(name) => table = name,
            None => {
                let _ = writeln!(out, "{table}.{line}");
            }
        }
    }
    out
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plugin_of_a_game_instance_sets_the_view_distance_of_a_player_of_a_proxy() {
    let cluster = tempfile::tempdir().unwrap();
    let ops = Lists::new("view-distance");
    let dir = only("test:commands");
    // The game instances of a test cluster have a view distance of 2.
    let game = dotted(&dir);
    let (games, proxy) = cluster_with(cluster.path(), &[&offline(&ops, &game)], &ops.toml()).await;
    let mut ann = join(proxy.local_addr(), "Ann").await;
    holds(&mut ann, 2).await;
    games[0].command("distance Ann 3");
    holds(&mut ann, 3).await;
    assert_eq!(ann.view_radius(), Some(3));
    games[0].command("distance Ann 5");
    holds(&mut ann, 5).await;
    assert_eq!(ann.view_radius(), Some(5));
    games[0].command("undistance Ann");
    holds(&mut ann, 2).await;
    proxy.shutdown().await;
    for game in games {
        game.shutdown().await;
    }
}
