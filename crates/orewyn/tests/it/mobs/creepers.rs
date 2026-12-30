//! Creepers: one walks up to a player and hisses, flint and steel lights one, a charged
//! one hits twice as far, griefing keeps or
//! takes the blocks, and a cat drives one off.

use crate::common::clock;
use crate::common::clock::{InGame, count_ticks, hurry};
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Fought, Other, TestClient};

use crate::common;
use crate::statistics::Screen;
use common::building::{joined, passes, providers, start, state};
use common::clients::only;
use common::mobs::removed;
use common::plugins;
use common::worlds::stays;

use crate::mobs_anger::fight;
use crate::mobs_hurt::{config, next, spawned};

/// The metadata of `Creeper`: the way that its fuse runs, and that it was lit.
const SWELL: u8 = 16;
const IGNITED: u8 = 18;
/// Where Ann stands when it goes off: 4 blocks from it, out of reach of it.
const BACK_OFF: &str = "execute at @e[type=creeper,limit=1] run tp Ann ~-4 ~ ~";

/// Ann with flint and steel, and a creeper beside her, which leaves her alone while she is
/// in creative mode.
async fn beside(data: &str, rules: &[&str]) -> (Instance, TestClient, i32) {
    let instance = start(&config(None), "stone").await;
    for rule in rules {
        instance.command(&format!("gamerule {rule}"));
    }
    let (ann, creeper) = next_to(&instance, data).await;
    (instance, ann, creeper)
}

/// The same on a running instance.
async fn next_to(instance: &Instance, data: &str) -> (TestClient, i32) {
    let mut ann = joined(instance, "Ann").await;
    instance.command("gamemode creative Ann");
    instance.command("give Ann flint_and_steel");
    instance.command(&format!("summon creeper 1.5 63 0.5 {data}"));
    let seen = next(&mut ann, |s| !spawned(s, "creeper").is_empty()).await;
    let creeper = spawned(&seen, "creeper")[0];
    (ann, creeper)
}

fn described(seen: &[Other], id: i32, index: u8) -> Vec<EntityDataValue> {
    let mut found = Vec::new();
    for other in seen {
        if let Other::Described { id: at, values } = other
            && *at == id
        {
            found.extend(values.iter().filter(|v| v.0 == index).map(|v| v.1.clone()));
        }
    }
    found
}

/// Lights the creeper and steps back. Returns what Ann sees of it until then.
async fn ignite(instance: &Instance, ann: &mut TestClient, creeper: i32) -> Vec<Other> {
    ann.use_entity(creeper, InteractionHand::MainHand)
        .await
        .unwrap();
    let seen = next(ann, |s| {
        !described(s, creeper, SWELL).is_empty() && !described(s, creeper, IGNITED).is_empty()
    })
    .await;
    instance.command(BACK_OFF);
    instance.command("gamemode survival Ann");
    seen
}

/// Lights the creeper, and returns what Ann sees of it until then, and of herself while its
/// fuse runs out and it goes off, until `done` holds for that.
async fn light(
    instance: &Instance,
    ann: &mut TestClient,
    creeper: i32,
    done: impl Fn(&[Fought]) -> bool,
) -> (Vec<Other>, Vec<Fought>) {
    let seen = ignite(instance, ann, creeper).await;
    let fought = fight(ann, done).await;
    (seen, fought)
}

#[tokio::test]
async fn a_lit_creeper_swells_and_explodes_with_vanillas_power() {
    let (instance, mut ann, creeper) = beside("", &[]).await;
    let hurts = |f: &Fought| matches!(f, Fought::Health(h) if *h < 20.0);
    let (seen, fought) = light(&instance, &mut ann, creeper, |s| s.iter().any(hurts)).await;

    let swells = described(&seen, creeper, SWELL);
    let swelling =
        |v: &EntityDataValue| matches!(v, EntityDataValue::Int { value } if value.0 == 1);
    assert!(swells.first().is_some_and(swelling), "{seen:#?}");
    let lit = described(&seen, creeper, IGNITED);
    assert!(!lit.is_empty(), "{seen:#?}");
    // Radius 3 does 10.33 damage 4 blocks away, which the world's easy difficulty makes 6.17.
    let hurt = fought
        .iter()
        .any(|f| matches!(f, Fought::Health(h) if (13.5..14.5).contains(h)));
    assert!(hurt, "{fought:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_charged_creeper_explodes_twice_as_far() {
    let (instance, mut ann, creeper) = beside("{powered:1b}", &[]).await;
    let dies = |f: &Fought| matches!(f, Fought::Died(_));
    let (_, fought) = light(&instance, &mut ann, creeper, |s| s.iter().any(dies)).await;

    let message = fought.iter().find_map(|f| match f {
        Fought::Died(message) => Some(message.as_str()),
        _ => None,
    });
    let blown_up = Some("death.attack.explosion.player(Ann,Creeper)");
    assert_eq!(message, blown_up, "{fought:#?}");
    instance.shutdown().await;
}

/// What the death screen says, once it comes.
async fn died(client: &mut TestClient) -> String {
    let deadline = clock::now() + Duration::from_secs(30);
    loop {
        assert!(clock::now() < deadline, "no death");
        let got = client.fought_in(Duration::from_millis(100)).await.unwrap();
        let message = got.into_iter().find_map(|f| match f {
            Fought::Died(message) => Some(message),
            _ => None,
        });
        if let Some(message) = message {
            return message;
        }
    }
}

/// Plugins decide the hit and the death after it, so both wait until the creeper is gone.
#[tokio::test]
async fn a_death_that_plugins_decide_names_the_creeper() {
    for plugin in ["test:sturdy", "test:death-keep"] {
        let dir = only(plugin);
        let config = plugins::config(&dir, &config(None));
        let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
            .await
            .inspect(count_ticks)
            .unwrap();
        // Charged, so that one blast kills with full health.
        let (mut ann, creeper) = next_to(&instance, "{powered:1b}").await;
        ignite(&instance, &mut ann, creeper).await;
        let message = died(&mut ann).await;
        assert_eq!(
            message, "death.attack.explosion.player(Ann,Creeper)",
            "{plugin}"
        );
        ann.respawn().await.unwrap();
        let screen = Screen::ask(&mut ann).await;
        assert_eq!(
            screen.of("killed_by", "minecraft:entity_type", "creeper"),
            Some(1),
            "{plugin}"
        );
        instance.shutdown().await;
    }
}

/// Lights a creeper with dirt beside it, under the `rules`, and waits until it went off.
async fn beside_dirt(rules: &[&str]) -> (Instance, TestClient) {
    let (instance, mut ann, creeper) = beside("", rules).await;
    instance.command("setblock 2 63 0 dirt");
    passes(&mut ann, [2, 63, 0], "dirt").await;
    let seen = ignite(&instance, &mut ann, creeper).await;
    // It is gone once it went off, and the blocks of the blast would be with it.
    if !removed(&seen, creeper) {
        next(&mut ann, |s| removed(s, creeper)).await;
    }
    (instance, ann)
}

#[tokio::test]
async fn a_creeper_takes_blocks_unless_mobs_may_not_grief() {
    hurry();
    let (instance, mut ann) = beside_dirt(&[]).await;
    passes(&mut ann, [2, 63, 0], "air").await;
    instance.shutdown().await;

    let (instance, mut ann) = beside_dirt(&["mob_griefing false"]).await;
    let dirt = state("dirt");
    stays(&mut ann, 500, |ann| ann.block_at(2, 63, 0) == dirt).await;
    instance.shutdown().await;
}

/// How far from Ann the creeper was when it last moved.
fn last_at(seen: &[Other], id: i32) -> Option<(f64, f64, f64)> {
    seen.iter().rev().find_map(|o| match o {
        Other::Moved {
            id: at, position, ..
        } if *at == id => Some(*position),
        _ => None,
    })
}

#[tokio::test]
async fn a_creeper_walks_up_hisses_and_calms_down_when_its_player_gets_away() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("summon creeper 8.5 63 0.5");
    let fuse = |way: i32| move |v: &EntityDataValue| matches!(v, EntityDataValue::Int { value } if value.0 == way);
    let seen = next(&mut ann, |s| {
        let creeper = spawned(s, "creeper");
        creeper
            .first()
            .is_some_and(|&c| described(s, c, SWELL).iter().any(fuse(1)))
    })
    .await;
    let creeper = spawned(&seen, "creeper")[0];
    let near = last_at(&seen, creeper).is_some_and(|at| (at.0 - 0.5).hypot(at.2 - 0.5) < 3.5);
    assert!(near, "{seen:#?}");

    instance.command("tp Ann -20.5 63 0.5");
    next(&mut ann, |s| {
        described(s, creeper, SWELL).iter().any(fuse(-1))
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_creeper_runs_from_a_cat() {
    let (instance, mut ann, creeper) = beside("", &[]).await;
    instance.command("summon cat 2.5 63 0.5");

    next(&mut ann, |s| {
        s.iter().any(|o| {
            matches!(o, Other::Moved { id, position, .. } if *id == creeper
                && (position.0 - 2.5).hypot(position.2 - 0.5) > 5.0)
        })
    })
    .await;
    instance.shutdown().await;
}
