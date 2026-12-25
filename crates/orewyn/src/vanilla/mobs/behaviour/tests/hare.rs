//! A rabbit: it hops with a rest between, and runs from players who are not in creative mode.

use orewyn_shared::world::mobs::{MobAction, MobPlayer, MobSenses};

use super::{ANIMAL, Floor, Mind, MobMind, alone, holding};
use crate::vanilla::mobs::behaviour::{Animal, Hare};

const RABBIT: Animal = Animal {
    hare: Some(Hare {
        flee: 2.2,
        breed: 0.8,
        look: 10.0,
    }),
    hostile: None,
    ..ANIMAL
};

/// The actions of `count` ticks on the ground with `players` near.
fn run(floor: &mut Floor, players: &[MobPlayer], count: usize) -> Vec<MobAction> {
    let mut mind = Mind::new(RABBIT, 7);
    (0..count)
        .map(|_| {
            let senses = MobSenses { players, ..alone() };
            mind.tick(senses, floor)
        })
        .collect()
}

#[test]
fn it_rests_between_hops() {
    let mut floor = Floor::default();
    let mut mind = Mind::new(RABBIT, 7);
    let mut hops = Vec::new();
    let mut walking = [holding("minecraft:wheat", 6.5)];
    walking[0].harmless = true;
    for tick in 0..400 {
        // In the air for the two ticks after a hop.
        let air = hops.last().is_some_and(|&at| tick - at <= 2);
        let senses = MobSenses {
            players: &walking,
            on_ground: !air,
            ..alone()
        };
        let action = mind.tick(senses, &mut floor);
        assert!(air || action.hop.is_some() || action.drive.ahead == 0.0);
        if action.hop.is_some() {
            hops.push(tick);
        }
    }
    assert!(hops.len() > 5, "{hops:?}");
    assert!(hops.windows(2).all(|w| w[1] - w[0] >= 12), "{hops:?}");
}

#[test]
fn it_runs_away_from_a_player_and_not_from_one_in_creative_mode() {
    let mut player = holding("minecraft:stick", 6.5);
    let away = |&[x, _, z]: &[i32; 3]| i64::from(x - 6).pow(2) + i64::from(z).pow(2) > 36;
    let mut floor = Floor::default();
    run(&mut floor, std::slice::from_ref(&player), 2_000);
    assert!(!floor.asked.is_empty());
    assert!(floor.asked.iter().all(away), "{:?}", floor.asked);

    // It strolls anywhere, also towards a harmless one.
    player.harmless = true;
    floor.asked.clear();
    run(&mut floor, &[player], 4_000);
    assert!(!floor.asked.iter().all(away), "{:?}", floor.asked);
}

#[test]
fn its_food_keeps_it_from_running() {
    let mut floor = Floor {
        flooded: true,
        ..Floor::default()
    };

    run(&mut floor, &[holding("minecraft:wheat", 6.5)], 100);

    assert!(floor.asked.contains(&[6, 63, 0]), "{:?}", floor.asked);
    assert!(
        floor.asked.iter().all(|&at| at == [6, 63, 0]),
        "{:?}",
        floor.asked
    );
}
