//! A plugin gives one player a view distance of its own (`host:clients/manage`).

use crate::common::chunk_views::holds;
use crate::common::clients::only;
use crate::common::rcon::Rcon;
use crate::common::reload;
use crate::common::scene;
use crate::common::worlds::join;

const PLUGIN: &str = "test:commands";

const CONFIG: &str = "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n\
    [worlds]\nview-distance = 3\n\
    [worlds.\"orewyn:world\"]\nphysics = \"vanilla:physics\"\nspawn = [0.5, 63.0, 0.5]\n\
    [plugin-limits]\nview-distance = 5\n";

#[tokio::test]
async fn each_player_has_the_view_distance_that_a_plugin_gives_it() {
    // Held to the end: the instance reloads without its plugins when the folder goes.
    let mut running = reload::start(scene::add(only(PLUGIN)), CONFIG).await;
    let address = running.instance.rcon_addr().unwrap();
    let mut admin = Rcon::connect(address).await;
    assert!(admin.login("eight888").await.unwrap());
    let (mut ann, _) = join(&running.instance, "Ann").await;
    let (mut bob, _) = join(&running.instance, "Bob").await;
    holds(&mut ann, 3).await;
    holds(&mut bob, 3).await;

    // Shorter for one, longer for the other.
    admin.run("distance Ann 2").await;
    admin.run("distance Bob 4").await;
    holds(&mut ann, 2).await;
    holds(&mut bob, 4).await;
    assert_eq!(ann.view_radius(), Some(2));
    assert_eq!(bob.view_radius(), Some(4));

    // The configured limit holds.
    admin.run("distance Ann 8").await;
    holds(&mut ann, 5).await;
    assert_eq!(ann.view_radius(), Some(5));

    // The client's own setting limits it.
    ann.set_view_distance(2).await.unwrap();
    holds(&mut ann, 2).await;
    let answer = admin.run("distanceof Ann").await;
    assert!(answer.contains("in force: 2"), "{answer}");
    ann.set_view_distance(10).await.unwrap();
    holds(&mut ann, 5).await;

    admin.run("undistance Ann").await;
    holds(&mut ann, 3).await;
    assert_eq!(ann.view_radius(), Some(3));
    holds(&mut bob, 4).await;

    // It ends when the plugin stops.
    running.dir.toggles.push((PLUGIN.to_owned(), false));
    running.save_config();
    holds(&mut bob, 3).await;
    assert_eq!(bob.view_radius(), Some(3));
    running.shutdown().await;
}

#[tokio::test]
async fn a_view_distance_ends_when_the_player_leaves() {
    let running = reload::start(scene::add(only(PLUGIN)), CONFIG).await;
    let address = running.instance.rcon_addr().unwrap();
    let mut admin = Rcon::connect(address).await;
    assert!(admin.login("eight888").await.unwrap());
    let (mut ann, _) = join(&running.instance, "Ann").await;
    holds(&mut ann, 3).await;
    admin.run("distance Ann 2").await;
    holds(&mut ann, 2).await;
    drop(ann);
    let (mut again, _) = join(&running.instance, "Ann").await;
    holds(&mut again, 3).await;
    running.shutdown().await;
}
