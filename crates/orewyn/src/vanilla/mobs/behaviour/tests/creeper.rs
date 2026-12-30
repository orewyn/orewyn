//! A mob that goes for players and explodes beside them.

use orewyn_shared::world::mobs::{Fuse, MobMind, Monster};

use super::super::Hostile;
use super::{ANIMAL, Animal, Floor, Mind, alone};

const CREEPER: Animal = Animal {
    hostile: Some(Hostile {
        monster: Monster {
            follow_range: 16.0,
            armor: 0.0,
            experience: [5, 5],
            undead: false,
            burns: false,
            alerts: false,
        },
        flee: 1.2,
    }),
    ..ANIMAL
};

/// The fuses of `ticks` ticks with a target `far` blocks off, seen or not.
fn fuses(mind: &mut Mind, far: f64, seen: bool, ticks: u32) -> Vec<Fuse> {
    let mut floor = Floor::default();
    let fuse = (0..ticks).filter_map(|_| {
        let mut senses = alone();
        senses.target = Some([0.5 + far, 63.0, 0.5].into());
        senses.sees_target = seen;
        mind.tick(senses, &mut floor).fuse
    });
    fuse.collect()
}

#[test]
fn it_swells_beside_its_target_and_explodes() {
    let mut mind = Mind::new(CREEPER, 2);
    assert_eq!(
        fuses(&mut mind, 2.5, true, 40),
        [Fuse::Swells, Fuse::Explodes]
    );
}

#[test]
fn it_calms_down_when_its_target_gets_away_or_out_of_sight() {
    for (far, seen) in [(8.0, true), (2.5, false)] {
        let mut mind = Mind::new(CREEPER, 2);
        assert_eq!(fuses(&mut mind, 2.5, true, 10), [Fuse::Swells]);
        assert_eq!(fuses(&mut mind, far, seen, 40), [Fuse::Shrinks]);
    }
}

#[test]
fn it_does_not_swell_for_a_target_that_is_far() {
    let mut mind = Mind::new(CREEPER, 2);
    assert_eq!(fuses(&mut mind, 4.0, true, 60), []);
}

#[test]
fn a_lit_one_explodes_with_nobody_near() {
    let mut mind = Mind::new(CREEPER, 2);
    let mut floor = Floor::default();
    let fuse: Vec<Fuse> = (0..30)
        .filter_map(|_| {
            let mut senses = alone();
            senses.ignited = true;
            mind.tick(senses, &mut floor).fuse
        })
        .collect();
    assert_eq!(fuse, [Fuse::Swells, Fuse::Explodes]);
}

#[test]
fn it_runs_from_a_cat() {
    let mut mind = Mind::new(CREEPER, 2);
    let mut floor = Floor::default();
    let cat = [[2.5, 63.0, 0.5].into()];
    for _ in 0..4 {
        let mut senses = alone();
        senses.feared = &cat;
        mind.tick(senses, &mut floor);
    }
    let away = floor.asked.iter().any(|&[x, _, _]| x < 0);
    assert!(away, "{:?}", floor.asked);
}
