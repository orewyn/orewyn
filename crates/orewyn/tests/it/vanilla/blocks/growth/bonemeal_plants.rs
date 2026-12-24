//! Bone meal on the plants that are there to be seen.

use orewyn_shared::world::behaviour::{Pos, Side};

use super::bonemeal::{at, used};
use super::{AT, Flat, state};

fn beside() -> [Pos; 4] {
    [Side::North, Side::South, Side::West, Side::East].map(|s| s.from(AT))
}

#[test]
fn a_bush_copies_itself_beside_it() {
    let (taken, blocks) = used(&Flat::new("grass_block", &[(AT, "bush")]));
    assert!(taken);
    assert!(
        beside()
            .iter()
            .all(|p| at(&blocks, *p).contains(&state("bush")))
    );
}

#[test]
fn a_dripleaf_grows_one_stem() {
    let above = Side::Up.from(AT);
    let (taken, blocks) = used(&Flat::new("clay", &[(AT, "big_dripleaf[facing=east]")]));
    assert!(taken);
    let stem = state("big_dripleaf_stem[facing=east]");
    assert!(at(&blocks, AT).contains(&stem));
    assert!(at(&blocks, above).contains(&state("big_dripleaf[facing=east]")));
}

#[test]
fn glow_lichen_spreads_to_a_face_beside_it() {
    let floor = "glow_lichen[down=true]";
    let (taken, blocks) = used(&Flat::new("stone", &[(AT, floor)]));
    assert!(taken);
    assert!(
        beside()
            .iter()
            .all(|p| at(&blocks, *p).contains(&state(floor)))
    );
}

#[test]
fn petals_grow_to_four_and_then_drop_one() {
    let (_, blocks) = used(&Flat::new(
        "grass_block",
        &[(AT, "pink_petals[flower_amount=3]")],
    ));
    assert!(at(&blocks, AT).contains(&state("pink_petals[flower_amount=4]")));
    let full = Flat::new("grass_block", &[(AT, "pink_petals[flower_amount=4]")]);
    // A full block takes the bone meal and drops a petal, and does not change.
    let (taken, blocks) = used(&full);
    assert!(taken && blocks.is_empty());
}

#[test]
fn pale_moss_carpet_climbs_a_wall() {
    let wall = Side::North.from(Side::Up.from(AT));
    let low = Side::North.from(AT);
    let carpet = "pale_moss_carpet[north=low]";
    let world = Flat::new("stone", &[(AT, carpet), (low, "stone"), (wall, "stone")]);
    let (taken, blocks) = used(&world);
    assert!(taken);
    let above = Side::Up.from(AT);
    let topper = state("pale_moss_carpet[bottom=false,north=low]");
    assert!(at(&blocks, above).contains(&topper));
    assert!(at(&blocks, AT).contains(&state("pale_moss_carpet[north=tall]")));
}

#[test]
fn a_nether_fungus_grows_on_its_nylium_only() {
    let (taken, blocks) = used(&Flat::new("crimson_nylium", &[(AT, "crimson_fungus")]));
    assert!(taken);
    let stem = state("crimson_stem");
    assert!(blocks.iter().any(|b| b.1 == stem));
    assert!(!used(&Flat::new("netherrack", &[(AT, "crimson_fungus")])).0);
}
