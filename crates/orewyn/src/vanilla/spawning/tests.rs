//! The numbers of the cycle, against those of vanilla 26.4.1.

use super::VanillaSpawning;
use super::category::Category;
use super::kinds::Traits;
use super::rules::is_slime_chunk;

#[test]
fn one_player_allows_each_category_its_stated_cap() {
    let caps: Vec<usize> = Category::ALL
        .map(|c| VanillaSpawning::cap(c, 289))
        .into_iter()
        .collect();
    assert_eq!(caps, [70, 10, 15, 5, 5, 5, 20]);
    // Two players far apart have twice the chunks.
    assert_eq!(VanillaSpawning::cap(Category::Monster, 578), 140);
}

#[test]
fn slime_chunks_are_those_of_vanilla() {
    // `WorldgenRandom.seedSlimeChunk(x, z, seed, 987234911L).nextInt(10) == 0`.
    for (x, z) in [
        (-20, -2),
        (-20, 17),
        (-20, 19),
        (-19, 5),
        (-19, 11),
        (-18, -9),
    ] {
        assert!(is_slime_chunk(x, z, 12_345), "{x} {z}");
    }
    assert!(!is_slime_chunk(-20, -3, 12_345));
    assert!(is_slime_chunk(1_000_001, -69_991, -9));
    assert!(is_slime_chunk(1_000_003, -69_993, -9));
}

#[test]
fn animals_stay_and_monsters_go_when_players_are_far() {
    let removable = |name, category, age| Traits::of(name, category).removable(age);
    assert!(removable("zombie", Category::Monster, 1));
    assert!(!removable("cow", Category::Creature, 100_000));
    assert!(removable("zombie_horse", Category::Creature, 1));
    assert!(!removable("cat", Category::Creature, 2400));
    assert!(removable("cat", Category::Creature, 2401));
    assert!(removable("cod", Category::WaterAmbient, 1));
    assert!(!removable("villager", Category::Creature, 100_000));
}
