//! A death that a step of one world finds reaches the players of another world in the same
//! tick as those of its own, and ends the scores of a mob for all of them.

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::model::marked_tick;
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::{Seen, SeenScoreboard, TestClient};

use crate::common::building::{joined, providers};
use crate::common::clock::{self, count_ticks};
use crate::common::movement::PATIENCE;
use crate::common::plugins::Dir;
use crate::common::scene::{self, In};
use crate::common::setups::with_mobs;
use crate::common::{self, worlds::seen_until};
use crate::mobs_hurt::spawned;

const OTHER: &str = "orewyn:other";

/// Ann in the default world and Bob in another, with a sidebar that shows scores.
async fn two_worlds() -> (Dir, Instance, TestClient, TestClient) {
    let dir = scene::add(common::packages::packages_of(&["orewyn_test_scoreboard"]));
    let world = "game-mode = \"survival\"\ngenerator = \"test:flat\"\nspawn = [0.5, 63.0, 0.5]\n";
    let worlds = format!(
        "[worlds]\nview-distance = 2\ndefault = \"orewyn:world\"\n\
         [worlds.\"orewyn:world\"]\n{world}[worlds.\"{OTHER}\"]\n{world}"
    );
    let config = common::plugins::config(&dir, &with_mobs(&worlds));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
        .expect("instance starts");
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    scene::teleport(&In(&instance, OTHER), "Bob", [0.5, 63.0, 0.5]);
    seen_until(&mut bob, |_, got| {
        got.iter().any(|s| matches!(s, Seen::Respawn { .. }))
    })
    .await;
    ann.command("setup").await.unwrap();
    (dir, instance, ann, bob)
}

/// A tamed wolf of `owner`, in the default world.
fn wolf(instance: &Instance, owner: &str, x: f64) {
    let id = offline_uuid(owner).into_bytes();
    let parts = id.as_chunks::<4>().0.iter();
    let parts: Vec<String> = parts
        .map(|&part| i32::from_be_bytes(part).to_string())
        .collect();
    let nbt = format!("{{Owner:[I;{}]}}", parts.join(","));
    scene::summon(instance, "wolf", [x, 63.0, 8.5], &nbt);
}

/// Reads until `count` things that `wanted` accepts were seen, and gives for each the tick
/// that sent it, which its mark ends.
async fn ticks_of(
    client: &mut TestClient,
    count: usize,
    wanted: impl Fn(&Seen) -> bool,
) -> Vec<u64> {
    let deadline = clock::now() + PATIENCE;
    let (mut ticks, mut unmarked) = (Vec::new(), 0);
    while ticks.len() < count {
        assert!(clock::now() < deadline, "{count} wanted, got {ticks:?}");
        let next = client.next_seen(Duration::from_millis(100)).await;
        let Some(seen) = next.expect("the client is connected") else {
            continue;
        };
        if wanted(&seen) {
            unmarked += 1;
        } else if let Seen::Ping(id) = seen
            && let Some(tick) = marked_tick(id)
        {
            ticks.extend(std::iter::repeat_n(tick, unmarked));
            unmarked = 0;
        }
    }
    ticks
}

fn death_of_another(s: &Seen) -> bool {
    matches!(s, Seen::Message(m) if m.contains("death.attack.") && !m.contains("(Ann)"))
}

#[tokio::test]
async fn a_death_in_one_world_reaches_another_in_the_same_tick() {
    // The plugins stay as long as their directory does.
    let (_dir, instance, mut ann, mut bob) = two_worlds().await;
    wolf(&instance, "Ann", 0.5);
    wolf(&instance, "Bob", 2.5);
    crate::mobs_hurt::next(&mut ann, |got| spawned(got, "wolf").len() == 2).await;
    instance.command("mark @e[type=wolf]");
    let marked = |s: &Seen| matches!(s, Seen::Scoreboard(SeenScoreboard::Score(_, _, 7)));
    seen_until(&mut bob, |_, got| {
        got.iter().filter(|s| marked(s)).count() == 2
    })
    .await;
    instance.kernel_stats().pace().mark_ticks();

    // Each owner is told of its wolf: Ann in the wolf's world, Bob in another.
    scene::fill(&instance, [0, 63, 8], [2, 63, 8], "lava");
    let own = ticks_of(&mut ann, 1, death_of_another).await;
    let other = ticks_of(&mut bob, 1, death_of_another).await;
    assert_eq!(own, other, "the owner of a tamed mob");

    // The bodies go, and with them the scores.
    let gone = |s: &Seen| matches!(s, Seen::Scoreboard(SeenScoreboard::ScoreRemoved(..)));
    let own = ticks_of(&mut ann, 2, gone).await;
    let other = ticks_of(&mut bob, 2, gone).await;
    assert_eq!(own, other, "the scores of a dead mob");

    scene::block(&instance, [0, 63, 0], "lava");
    let told = |s: &Seen| matches!(s, Seen::Message(m) if m.contains("death.attack.") && m.contains("(Ann)"));
    let own = ticks_of(&mut ann, 1, told).await;
    let other = ticks_of(&mut bob, 1, told).await;
    assert_eq!(own, other, "a death message");
    instance.shutdown().await;
}
