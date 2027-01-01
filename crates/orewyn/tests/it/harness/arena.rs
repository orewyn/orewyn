//! The arena of the harness: a native mob and a plugin mob each find their way around a wall
//! to a player (`cargo xtask plugins` builds the plugin; `cargo xtask extract-data` makes the
//! data).

use orewyn::tools::harness::prelude::*;

use super::common::package;

/// Where the player stands: the spawn point of a run.
const PLAYER: [f64; 3] = [0.5, 64.0, 0.5];

/// The arena with a wall between the player and a mob at `x = 8`.
fn walled() -> Scenario {
    Scenario::new()
        .arena()
        .player("alice")
        .watch_entities("alice")
        .plugin(package("orewyn_test_scene"))
        .console(1, "scene fill orewyn:world 4 64 -3 4 65 3 minecraft:stone")
}

/// The mob got to the player, and never stood in the wall on its way.
fn walked_around(view: &View, kind: &str) {
    let seen = view.entities("alice");
    assert!(
        view.reached("alice", kind, PLAYER, 3.0).is_some(),
        "{seen:?}"
    );
    let in_wall = |s: &Sighting| {
        let [x, _, z] = s.at;
        (4.0..5.0).contains(&x) && (-3.0..4.0).contains(&z)
    };
    assert!(!seen.iter().any(in_wall), "{seen:?}");
}

#[test]
fn a_native_mob_follows_its_food_around_a_wall() {
    walled()
        .console(2, "scene give alice 1 minecraft:carrot")
        .console(3, "scene summon orewyn:world minecraft:pig 8.5 64 0.5")
        .steps(80)
        .assert(|view| walked_around(view, "pig"));
}

#[test]
fn a_plugin_mob_walks_around_a_wall_to_a_player() {
    walled()
        .plugin(package("orewyn_test_mobs"))
        .console(3, "worm 8 64 0")
        .steps(80)
        .assert(|view| walked_around(view, "silverfish"));
}

#[test]
fn a_provider_runs_the_mobs_of_the_arena() {
    Scenario::new()
        .arena()
        .plugin(package("orewyn_test_herd"))
        .mobs("test:herd")
        .player("alice")
        .watch_entities("alice")
        // The cows of the herd walk ahead and look at no player; vanilla's would stroll.
        .plugin(package("orewyn_test_scene"))
        .console(1, "scene summon orewyn:world minecraft:cow 8.5 64 0.5")
        .steps(20)
        .assert(|view| {
            let cows = view.entities("alice");
            let went = cows.iter().any(|s| s.at[2] > 4.0);
            assert!(went, "{cows:?}");
        });
}

#[test]
fn a_scenario_turns_off_a_plugin_of_its_own_packages() {
    walled()
        .plugin(package("orewyn_test_mobs"))
        .without("test:mobs")
        // The command of the plugin makes its mob, so it makes none now.
        .console(3, "worm 8 64 0")
        .steps(10)
        .assert(|view| {
            let seen = view.entities("alice");
            assert!(seen.is_empty(), "{seen:?}");
        });
}

#[test]
fn bats_and_glow_squid_spawn_in_the_dark_of_the_arena() {
    Scenario::new()
        .arena()
        .seed(1)
        .player("alice")
        .watch_entities("alice")
        // A closed room and a lake under the floor, each within what one fill may change.
        .plugin(package("orewyn_test_scene"))
        .console(
            1,
            "scene fill orewyn:world -22 10 -22 22 25 22 minecraft:air",
        )
        // A step of its own: a plugin writes that many blocks once in a tick.
        .console(
            2,
            "scene fill orewyn:world -22 -20 -22 22 -5 22 minecraft:water",
        )
        .steps(200)
        .assert(|view| {
            let seen = view.entities("alice");
            for kind in ["bat", "glow_squid"] {
                assert!(seen.iter().any(|s| s.kind == kind), "no {kind}: {seen:?}");
            }
        });
}
