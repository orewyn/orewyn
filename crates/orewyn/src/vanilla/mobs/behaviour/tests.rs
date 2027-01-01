//! A mind in a flat world that is drawn by hand: what it walks to and what it leaves alone.

use orewyn_shared::world::BlockPos;
use orewyn_shared::world::mobs::{MobAction, MobMind, MobPlayer, MobSenses, MobWorld};
use orewyn_shared::world::paths::{FoundPath, PathQuery};

use super::{Animal, Mind};

mod bee;
mod creeper;
mod curl;
mod eggs;
mod family;
mod fish;
mod graze;
mod hare;
mod hover;
mod hunter;

const ANIMAL: Animal = Animal {
    health: Some(10.0),
    panic: 2.0,
    speed: 0.25,
    tempt: 1.2,
    food: &["minecraft:wheat"],
    follow_parent: 1.25,
    feeds: &["minecraft:wheat"],
    ..Animal::PLAIN
};

/// A floor at y = 62, under water where `flooded`.
#[derive(Default)]
struct Floor {
    flooded: bool,
    grassy: bool,
    asked: Vec<[i32; 3]>,
}

impl MobWorld for Floor {
    fn find_path(&mut self, query: &PathQuery) -> Option<FoundPath> {
        let target = query.targets[0];
        self.asked.push(target.into());
        Some(FoundPath {
            nodes: vec![target],
            target,
            reached: true,
            distance: 0.0,
            climb_to: None,
        })
    }

    fn solid(&self, BlockPos { y, .. }: BlockPos) -> bool {
        y < 63
    }

    fn water(&self, BlockPos { y, .. }: BlockPos) -> bool {
        self.flooded && y == 63
    }

    fn grazeable(&self, _: BlockPos) -> bool {
        self.grassy
    }

    fn wooden_door(&self, _: BlockPos) -> bool {
        false
    }
}

/// A grown animal at the middle of the floor, with no other.
fn alone() -> MobSenses<'static> {
    MobSenses {
        feet: [0.5, 63.0, 0.5].into(),
        velocity: [0.0; 3].into(),
        yaw: 0.0,
        size: [0.9, 1.4, 1.3],
        on_ground: true,
        players: &[],
        id: 1,
        baby: false,
        in_love: false,
        peers: &[],
        sees_target: false,
        ignited: false,
        feared: &[],
        riders: &[],
        pushed: false,
        tamed: false,
        attributes: None,
        parents: None,
        variant: None,
        resting: false,
        note: None,
        jukebox: None,
        leash: None,
        hurt: false,
        attacked: false,
        curled: false,
        undead: &[],
        sitting: false,
        owner: None,
        threat: None,
        target: None,
        forage: None,
        breaks_doors: false,
        near: &[],
        hurt_by: None,
        items: &[],
        held: None,
        clicked: None,
    }
}

/// The actions of `count` ticks of an `animal` that stays at the middle of the floor.
fn run(animal: Animal, floor: &mut Floor, players: &[MobPlayer], count: usize) -> Vec<MobAction> {
    let mut mind = Mind::new(animal, 7);
    (0..count)
        .map(|_| {
            let senses = MobSenses { players, ..alone() };
            mind.tick(senses, floor)
        })
        .collect()
}

/// The actions of 4,000 ticks of the plain animal.
fn ticks(floor: &mut Floor, players: &[MobPlayer]) -> Vec<MobAction> {
    run(ANIMAL, floor, players, 4_000)
}

fn holding(item: &str, x: f64) -> MobPlayer {
    MobPlayer {
        harmless: false,
        id: 1,
        feet: [x, 63.0, 0.5].into(),
        eye_y: 64.62,
        held: [None, Some(item.to_owned())],
        frightening: false,
    }
}

#[test]
fn it_strolls_to_blocks_that_it_can_stand_on() {
    let mut floor = Floor::default();

    let actions = ticks(&mut floor, &[]);

    assert!(!floor.asked.is_empty());
    assert!(
        floor.asked.iter().all(|&[_, y, _]| y == 63),
        "{:?}",
        floor.asked
    );
    assert!(actions.iter().any(|a| a.drive.ahead > 0.0));
}

#[test]
fn it_does_not_stroll_into_water() {
    let mut floor = Floor {
        flooded: true,
        ..Floor::default()
    };

    ticks(&mut floor, &[]);

    assert!(floor.asked.is_empty(), "{:?}", floor.asked);
}

#[test]
fn it_heads_for_food_in_the_off_hand_and_not_for_other_things() {
    let mut floor = Floor {
        flooded: true,
        ..Floor::default()
    };
    ticks(&mut floor, &[holding("minecraft:stick", 6.5)]);
    assert!(floor.asked.is_empty());

    ticks(&mut floor, &[holding("minecraft:wheat", 6.5)]);
    assert!(floor.asked.contains(&[6, 63, 0]), "{:?}", floor.asked);
}

#[test]
fn it_does_not_follow_food_that_is_too_far() {
    let mut floor = Floor {
        flooded: true,
        ..Floor::default()
    };

    ticks(&mut floor, &[holding("minecraft:wheat", 11.5)]);

    assert!(floor.asked.is_empty(), "{:?}", floor.asked);
}

#[test]
fn a_walking_mob_keeps_its_way_while_it_looks_behind() {
    let behind = [MobPlayer {
        harmless: false,
        held: [None, None],
        frightening: false,
        ..holding("", -3.5)
    }];
    let mut floor = Floor::default();
    let mut mind = Mind::new(ANIMAL, 7);
    let mut yaw = 0.0;

    for _ in 0..4_000 {
        let senses = MobSenses {
            yaw,
            players: &behind,
            ..alone()
        };
        let action = mind.tick(senses, &mut floor);
        yaw = action.yaw;
        if action.drive.ahead > 0.0 {
            let [x, _, z] = floor.asked.last().copied().unwrap_or_default();
            #[allow(clippy::cast_possible_truncation, reason = "an angle fits")]
            let way = f64::from(z).atan2(f64::from(x)).to_degrees() as f32 - 90.0;
            let off = (action.yaw - way + 540.0).rem_euclid(360.0) - 180.0;
            assert!(off.abs() < 0.1, "{off}");
        }
    }
}

#[test]
fn a_leashed_mob_walks_after_its_holder_and_stays_when_near() {
    for (x, walks) in [(8.5, true), (1.5, false)] {
        let mut floor = Floor::default();
        let mut mind = Mind::new(ANIMAL, 7);
        for _ in 0..400 {
            let senses = MobSenses {
                leash: Some([x, 63.0, 0.5].into()),
                ..alone()
            };
            mind.tick(senses, &mut floor);
        }
        // It strolls nowhere else.
        assert!(
            floor.asked.iter().all(|&at| at == [8, 63, 0]),
            "{:?}",
            floor.asked
        );
        assert_eq!(!floor.asked.is_empty(), walks);
    }
}
