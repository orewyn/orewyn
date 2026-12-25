//! An animal that lays: how long it waits, and that a baby does not lay.

use orewyn_shared::world::mobs::MobSenses;

use super::{ANIMAL, Animal, Floor, Mind, MobMind, alone};

const HEN: Animal = Animal {
    lays: true,
    ..ANIMAL
};

/// The ticks of the first 40,000 in which `animal` lays.
fn laid(animal: Animal, baby: bool) -> Vec<u32> {
    let mut floor = Floor::default();
    let mut mind = Mind::new(animal, 7);
    (1..=40_000)
        .filter(|_| {
            let senses = MobSenses { baby, ..alone() };
            mind.tick(senses, &mut floor).lays
        })
        .collect()
}

#[test]
fn a_grown_hen_lays_every_five_to_ten_minutes() {
    let ticks = laid(HEN, false);

    assert!(ticks.len() >= 3, "{ticks:?}");
    let mut last = 0;
    for tick in ticks {
        assert!(
            (6_000..12_000).contains(&(tick - last)),
            "{tick} after {last}"
        );
        last = tick;
    }
}

#[test]
fn a_chick_and_an_animal_that_does_not_lay_lay_nothing() {
    assert_eq!(laid(HEN, true), Vec::<u32>::new());
    assert_eq!(laid(ANIMAL, false), Vec::<u32>::new());
}
