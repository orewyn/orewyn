use orewyn_shared::world::mobs::Graze;

use super::*;

/// The ticks at which a mob that grazes lowers its head and takes the bite.
fn steps(grazes: bool, grassy: bool) -> [Vec<usize>; 2] {
    let mut floor = Floor {
        grassy,
        ..Floor::default()
    };
    let mut mind = Mind::new(Animal { grazes, ..ANIMAL }, 7);
    let actions: Vec<MobAction> = (0..8_000).map(|_| mind.tick(alone(), &mut floor)).collect();
    [Graze::Starts, Graze::Bites].map(|step| {
        let at = actions.iter().enumerate();
        at.filter(|(_, a)| a.graze == Some(step))
            .map(|(tick, _)| tick)
            .collect()
    })
}

#[test]
fn it_bites_36_ticks_after_it_lowers_its_head() {
    let [starts, bites] = steps(true, true);

    assert!(!starts.is_empty());
    let between: Vec<usize> = starts.iter().zip(&bites).map(|(s, b)| b - s).collect();
    assert!(
        between.iter().all(|&t| (34..=36).contains(&t)),
        "{between:?}"
    );
}

#[test]
fn it_eats_only_grass_and_only_a_mob_that_grazes() {
    let none: [Vec<usize>; 2] = Default::default();
    assert_eq!(steps(true, false), none);
    assert_eq!(steps(false, true), none);
}
