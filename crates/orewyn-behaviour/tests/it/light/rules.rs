//! The propagation rules of the vanilla light engine, on a small world.

use crate::light::common;

use common::*;
use orewyn_model::model::lighting::Lighting as _;
use orewyn_shared::world::SectionLight;

#[test]
fn open_air_has_full_sky_light_and_no_block_light() {
    let (c, l) = light_with(|_, _, _| None);
    for s in &l.sky {
        assert_eq!(*s, SectionLight::Uniform(15));
    }
    for s in &l.block {
        assert_eq!(*s, SectionLight::Uniform(0));
    }
    assert_eq!(
        l.sky.len(),
        4,
        "two chunk sections and one more on each side"
    );
    assert_eq!(sky(&c, &l, 3, 0, 3), 15);
}

#[test]
fn a_torch_loses_one_level_for_each_block() {
    let (c, l) = light_with(|x, y, z| (x == 4 && y == 0 && z == 4).then_some(TORCH));
    assert_eq!(block(&c, &l, 4, 0, 4), 14);
    assert_eq!(block(&c, &l, 5, 0, 4), 13);
    assert_eq!(block(&c, &l, 4, 3, 4), 11);
    assert_eq!(block(&c, &l, 6, 1, 6), 14 - 5);
    assert_eq!(block(&c, &l, 15, 0, 4), 3);
}

#[test]
fn block_light_crosses_chunk_borders_in_both_directions() {
    // A torch at x = -1 in the western chunk lights x = 0 in the middle chunk.
    let (c, l) = light_with(|x, y, z| (x == -1 && y == 0 && z == 4).then_some(TORCH));
    assert_eq!(block(&c, &l, 0, 0, 4), 13);
    assert_eq!(block(&c, &l, 5, 0, 4), 8);
}

#[test]
fn stone_blocks_light_and_glowstone_shines_out_of_it() {
    let (c, l) = light_with(|x, y, z| match (x, y, z) {
        (4, 0, 4) => Some(GLOWSTONE),
        (5 | 3, 0, 4) | (4, 1 | -1, 4) | (4, 0, 5) => Some(STONE),
        _ => None,
    });
    assert_eq!(block(&c, &l, 4, 0, 4), 15);
    assert_eq!(block(&c, &l, 5, 0, 4), 0, "light does not enter stone");
    // the one open side, towards -z, passes it on
    assert_eq!(block(&c, &l, 4, 0, 3), 14);
}

#[test]
fn water_takes_away_one_more_level_for_each_block() {
    let (c, l) = light_with(|_, y, _| (y < 0).then_some(WATER));
    // a lake: the top is lit from above by 15 - 1
    assert_eq!(sky(&c, &l, 4, -1, 4), 14);
    assert_eq!(sky(&c, &l, 4, -2, 4), 13);
    assert_eq!(sky(&c, &l, 4, -5, 4), 10);
}

#[test]
fn sky_light_fades_under_an_overhang() {
    // A one block roof at y = 10 from x = 8 to the east: open sky to the west of it.
    let (c, l) = light_with(|x, y, _| (y == 10 && x >= 8).then_some(STONE));
    assert_eq!(sky(&c, &l, 7, 9, 3), 15);
    assert_eq!(sky(&c, &l, 8, 9, 3), 14);
    assert_eq!(sky(&c, &l, 10, 9, 3), 12);
    assert_eq!(sky(&c, &l, 10, 11, 3), 15, "above the roof");
    assert_eq!(sky(&c, &l, 10, 10, 3), 0, "inside the roof");
    // lower down, the dark under the roof gets light from the open side
    assert_eq!(sky(&c, &l, 8, 0, 3), 14);
}

#[test]
fn a_column_of_glass_keeps_sky_light_at_15() {
    let (c, l) = light_with(|x, y, z| (x == 4 && z == 4 && y < 5).then_some(GLASS));
    assert_eq!(sky(&c, &l, 4, 0, 4), 15);
    assert_eq!(sky(&c, &l, 4, -16, 4), 15);
}

#[test]
fn a_floor_makes_a_dark_underground() {
    let (c, l) = light_with(|_, y, _| (y < 0).then_some(STONE));
    assert_eq!(sky(&c, &l, 4, 0, 4), 15);
    assert_eq!(sky(&c, &l, 4, -1, 4), 0);
    assert_eq!(sky(&c, &l, 4, -16, 4), 0);
    assert_eq!(
        l.sky[0],
        SectionLight::Uniform(0),
        "the section below the world is dark"
    );
}

#[test]
fn a_cave_gets_light_from_its_mouth_only() {
    // A tunnel at y = -3 to -2 along x under stone, reached by a shaft at x = 0.
    let (c, l) = light_with(|x, y, z| {
        let shaft = x == 0 && z == 4;
        let tunnel = (-3..=-2).contains(&y) && z == 4;
        (y < 1 && !shaft && !tunnel).then_some(STONE)
    });
    assert_eq!(sky(&c, &l, 0, -2, 4), 15);
    assert_eq!(sky(&c, &l, 1, -2, 4), 14);
    assert_eq!(sky(&c, &l, 5, -2, 4), 10);
    assert_eq!(sky(&c, &l, 15, -2, 4), 0);
}

#[test]
fn shapes_that_meet_without_a_gap_stop_the_light() {
    // A wall of panes across x = 5 that block north and south faces only: light goes east and
    // west through the open faces. Panes next to each other along z meet with full faces.
    let (c, l) = light_with(|x, y, z| match (x, y, z) {
        (4, 0, 4) => Some(TORCH),
        (4, 0, 5 | 6) => Some(SIDE_PANE),
        _ => None,
    });
    // Straight on, the pane's full face meets the torch: the light has to go round, one level
    // lost for each of the three steps. Without the pane it would be 13.
    assert_eq!(block(&c, &l, 4, 0, 5), 11);
    assert_eq!(block(&c, &l, 4, 0, 3), 13);
}

#[test]
fn a_chunk_with_no_neighbours_is_lit_as_if_walled_in() {
    let c = chunk(0, 0);
    let l = lighting().light_chunk(&c, &[]).unwrap();
    assert_eq!(sky(&c, &l, 0, 0, 0), 15);
}

#[test]
fn the_same_input_gives_the_same_light() {
    let f = |x: i32, y: i32, z: i32| ((x * 7 + y * 3 + z) % 11 == 0).then_some(STONE);
    assert_eq!(light_with(f).1, light_with(f).1);
}

#[test]
fn a_dimension_without_sky_light_has_a_lit_zero_sky_layer() {
    let mut c = chunk_with(0, 0, |x, y, z| {
        (x == 4 && y == 0 && z == 4).then_some(TORCH)
    });
    c.dimension.sky_light = false;
    let l = lighting().light_chunk(&c, &[]).unwrap();
    assert_eq!(l.sky, vec![SectionLight::Uniform(0); 4]);
    assert!(l.is_lit(), "so the chunk is not lit again");
    assert_eq!(block(&c, &l, 5, 0, 4), 13);
}

#[test]
fn water_and_air_differ_only_in_what_they_take_from_falling_light() {
    let lighting = lighting();
    assert!(lighting.only_dims_falling_light(AIR, WATER));
    assert!(lighting.only_dims_falling_light(WATER, AIR));
    for other in [STONE, TORCH, GLOWSTONE, SLAB] {
        assert!(!lighting.only_dims_falling_light(AIR, other), "{other}");
    }
}
