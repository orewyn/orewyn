//! `host:clients`: a plugin kicks a player, sets one back, and changes the
//! game mode and abilities, reads the client's information and latency,
//! and reads its own settings (milestone 0.0.10).

use crate::common;
use crate::common::clock;

use std::time::Duration;

use common::clients::only;
use common::holds::seen_exactly;
use common::plugins;
use common::worlds::{TWO_WORLDS, join, next_seen, seen_until};
use orewyn::tools::testclient::Seen;

#[tokio::test]
async fn a_plugin_kicks_a_player_in_play_with_a_reason() {
    let instance = plugins::start(&only("test:kicker"), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    assert_eq!(
        next_seen(&mut ann).await,
        Seen::Disconnected("Flying is not enabled on this server".into())
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_kicks_a_player_with_a_coloured_bold_reason() {
    let instance = plugins::start(&only("test:styled-kicker"), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    assert_eq!(
        next_seen(&mut ann).await,
        Seen::Disconnected("[red]*Flying* is not enabled".into())
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_setback_teleports_and_moves_before_the_confirmation_are_dropped() {
    let instance = plugins::start(&only("test:setback"), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let got = vec![next_seen(&mut ann).await];
    let Some(Seen::Teleport {
        id,
        position,
        rotation,
    }) = got.first().cloned()
    else {
        panic!("no teleport in {got:?}");
    };
    assert_eq!((position, rotation), ((3.5, 70.0, -2.5), (90.0, 10.0)));
    // A move that was in flight: the edge drops it, so the position that
    // the plugin reads a second after the setback is still the target.
    ann.move_to(100.0, 64.0, 100.0).await.unwrap();
    clock::sleep(Duration::from_millis(200)).await;
    ann.confirm_teleport(id, position).await.unwrap();
    assert_eq!(
        seen_exactly(&mut ann, 1).await,
        [Seen::Message("at 3.5 70 -2.5".into())]
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_sets_creative_and_reads_the_game_mode_and_abilities_back() {
    let instance = plugins::start(&only("test:creative"), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    assert_eq!(
        seen_exactly(&mut ann, 3).await,
        [
            Seen::GameMode(1),
            Seen::Abilities {
                may_fly: true,
                flying: false,
                instabuild: true,
                fly_speed: 0.05,
            },
            Seen::Message("creative, instabuild true".into()),
        ]
    );
    // The client's own abilities packet tells the host that it flies.
    ann.set_flying(true).await.unwrap();
    assert_eq!(
        seen_exactly(&mut ann, 1).await,
        [Seen::Message("flying".into())]
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_reads_the_client_information_and_the_latency() {
    let instance = plugins::start(&only("test:info"), TWO_WORLDS).await;
    let mut ann = orewyn::tools::testclient::TestClient::connect(instance.local_addr())
        .await
        .unwrap();
    ann.hello.locale = "en_gb".into();
    ann.recipe_book = false;
    ann.hello.channels = vec!["acme:one".into(), "acme:two".into()];
    ann.login("Ann", |_, _| {}).await.unwrap();
    ann.configure(None).await.unwrap();
    ann.join().await.unwrap();
    assert_eq!(
        seen_exactly(&mut ann, 2).await,
        [
            Seen::Message("vanilla en_gb [acme:one acme:two] right".into()),
            Seen::Message("latency measured".into()),
        ]
    );
    instance.shutdown().await;
}

/// Regression for #1831: the channels that are kept are valid identifiers of a
/// bounded length, so a client cannot make the instance hold megabytes.
#[tokio::test]
async fn a_plugin_sees_only_valid_channels_of_a_bounded_length() {
    let instance = plugins::start(&only("test:info"), TWO_WORLDS).await;
    let mut ann = orewyn::tools::testclient::TestClient::connect(instance.local_addr())
        .await
        .unwrap();
    ann.recipe_book = false;
    let longest = format!("acme:{}", "a".repeat(123));
    ann.hello.channels = (0..127)
        .map(|n| format!("acme:{n:0>200}"))
        .chain(["not a channel".into(), longest.clone(), "acme:one".into()])
        .collect();
    ann.login("Ann", |_, _| {}).await.unwrap();
    ann.configure(None).await.unwrap();
    ann.join().await.unwrap();
    assert_eq!(
        seen_until(&mut ann, |_, got| !got.is_empty()).await.first(),
        Some(&Seen::Message(format!(
            "vanilla en_us [{longest} acme:one] right"
        )))
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_reads_its_own_settings_and_not_another_plugins() {
    let dir = only("test:settings")
        .settings("test:settings", "max-speed = 0.7, alerts = true")
        .settings("test:kicker", "secret = \"x\"");
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    assert_eq!(
        seen_exactly(&mut ann, 1).await,
        [Seen::Message(
            "Some(0.7) Some(\"true\") [alerts max-speed]".into()
        )]
    );
    instance.shutdown().await;
}

/// The manifest of the package gives the plugin a default `config.toml`: the
/// instance writes it into the plugin's folder, the plugin reads it, and a file
/// that the admin wrote is never replaced.
#[tokio::test]
async fn a_default_file_is_written_once_and_the_admins_file_stays() {
    let said = |speed: &str| [Seen::Message(format!("Some({speed}) None [max-speed]"))];
    let dir = only("test:settings");
    let file = dir.path.join("test.settings/config.toml");
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    assert_eq!(seen_exactly(&mut ann, 1).await, said("0.5"));
    instance.shutdown().await;
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "max-speed = 0.5\n");

    std::fs::write(&file, "max-speed = 0.9\n").unwrap();
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    assert_eq!(seen_exactly(&mut ann, 1).await, said("0.9"));
    instance.shutdown().await;
}

/// A plugin reads a list of a nested table with its line, adds a key that the
/// file lacks and hears of an edit while the instance runs. The admin's
/// comments stay.
#[tokio::test]
async fn a_key_is_added_and_an_edit_reaches_the_plugin_without_a_restart() {
    let dir = only("test:config");
    let file = dir.path.join("test.config/config.toml");
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    // The key is there from the next tick, and the plugin hears of it.
    assert_eq!(
        seen_exactly(&mut ann, 2).await,
        [
            Seen::Message("Ok(true) Some(\"sky@3\") None None".into()),
            Seen::Message("config.toml Some(\"sky@3\") Some(\"8@5\") None".into()),
        ]
    );

    // The key reaches the file, under its comment.
    let added = "# The arenas.\n[arena]\nnames = [\"pit\", \"sky\"]\n\
                     # Players in an arena.\nsize = 8\n";
    let mut tries = 0;
    while std::fs::read_to_string(&file).unwrap() != added {
        tries += 1;
        assert!(tries < 100, "{}", std::fs::read_to_string(&file).unwrap());
        clock::sleep(Duration::from_millis(100)).await;
    }

    std::fs::write(&file, format!("speed = 2 # mine\n{added}")).unwrap();
    let after = [Seen::Message(
        "config.toml Some(\"sky@4\") Some(\"8@6\") Some(\"2\")".into(),
    )];
    assert_eq!(seen_exactly(&mut ann, 1).await, after);
    instance.shutdown().await;
}

#[tokio::test]
async fn every_plugin_of_the_package_starts() {
    let dir = plugins::package_of("orewyn_test_clients");
    // Some of them decide the same field, which needs an order to start together.
    let rank = "[events]\nrank = [\"test:richevents\", \"test:chat\", \"test:traveller\", \
                \"test:item-on-block\", \"test:take-honeycomb\", \"test:take-axe\", \
                \"test:strip-log\", \"test:scrape-copper\"]\n";
    let instance = plugins::start(&dir, &format!("{TWO_WORLDS}{rank}")).await;
    let disabled = &instance.load_report().disabled;
    assert!(disabled.is_empty(), "{disabled:?}");
    instance.shutdown().await;
}
