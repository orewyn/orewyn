//! Plants that grow in a line, and vines.

use orewyn_shared::world::behaviour::{BlockBehaviour, Pos, Side};
use orewyn_shared::world::ticks::TickRandom;

use super::{AT, Flat, RULES, only, state};

/// Grows upward until the plant is `most` blocks tall, and no taller.
fn column(ground: &str, plant: &str, extra: &[(Pos, &str)], most: i32) {
    let mut blocks = vec![(AT, plant)];
    blocks.extend_from_slice(extra);
    let mut world = Flat::new(ground, &blocks);
    for seed in 0..3000 {
        for y in 0..most + 2 {
            let pos = [AT[0], AT[1] + y, AT[2]];
            let reaction = world.random_tick(pos, seed * 31 + u64::from(y.unsigned_abs()));
            world.apply(reaction);
        }
    }
    let height = (0..20)
        .take_while(|y| {
            format!("minecraft:{plant}").starts_with(world.name([AT[0], AT[1] + y, AT[2]]))
        })
        .count();
    assert_eq!(height, most.unsigned_abs() as usize, "{plant}");
}

#[test]
fn cane_and_cactus_stop_at_three_blocks() {
    column("sand", "sugar_cane", &[], 3);
    column("sand", "cactus[age=9]", &[], 3);
}

#[test]
fn bamboo_and_vines_grow_in_a_line() {
    let mut bamboo = Flat::new("grass_block", &[(AT, "bamboo_sapling")]);
    let above = [AT[0], AT[1] + 1, AT[2]];
    assert!(bamboo.grow(AT, 200, |w| w.name(above) == "minecraft:bamboo"));
    let vines = Flat::new("stone", &[(AT, "twisting_vines[age=3]")]);
    assert_eq!(vines.outcomes(AT, above), only(&["twisting_vines[age=4]"]));
}

#[test]
fn a_vine_spreads_along_a_wall() {
    let wall: Vec<(Pos, &str)> = (0..3)
        .map(|y| ([AT[0], AT[1] + y, AT[2] - 1], "stone"))
        .chain([([AT[0], AT[1] + 1, AT[2]], "vine[north=true]")])
        .collect();
    let world = Flat::new("stone", &wall);
    let vine = [AT[0], AT[1] + 1, AT[2]];
    assert!(
        world
            .outcomes(vine, AT)
            .contains(&state("vine[north=true]"))
    );
}

/// As vanilla: a vine that loses its support breaks in its scheduled tick, not at once.
#[test]
fn a_growing_vine_breaks_a_tick_after_its_support() {
    for vine in ["twisting_vines", "twisting_vines_plant"] {
        let ground = [AT[0], AT[1] - 1, AT[2]];
        let world = Flat::new("stone", &[(ground, "air"), (AT, vine)]);
        let at = state(vine);
        let kept = RULES
            .blocks
            .update_shape(&world, AT, at, Side::Down, state("air"));
        assert_eq!(kept, at, "{vine}");
        assert!(RULES.blocks.tick_after_update(&world, AT, at).is_some());
        let mut random = TickRandom::new(&[0]);
        let tick = RULES.blocks.scheduled_tick(&world, AT, at, &mut random);
        assert_eq!(tick.blocks, [(AT, state("air"))], "{vine}");
    }
}

#[test]
fn a_new_head_turns_the_old_one_into_the_plant() {
    for (vine, side) in [("twisting_vines", Side::Up), ("weeping_vines", Side::Down)] {
        let head = state(&format!("{vine}[age=3]"));
        let support = side.opposite().from(AT);
        let world = Flat::new(
            "stone",
            &[(support, "stone"), (AT, vine), (side.from(AT), vine)],
        );
        let next = RULES.blocks.update_shape(&world, AT, head, side, head);
        assert_eq!(next, state(&format!("{vine}_plant")), "{vine}");
    }
}

/// As vanilla's `destroyBlock`: what breaks under water leaves the water.
#[test]
fn broken_kelp_leaves_its_water() {
    for kelp in ["kelp", "kelp_plant"] {
        let ground = [AT[0], AT[1] - 1, AT[2]];
        let world = Flat::new("stone", &[(ground, "air"), (AT, kelp)]);
        let mut random = TickRandom::new(&[0]);
        let tick = RULES
            .blocks
            .scheduled_tick(&world, AT, state(kelp), &mut random);
        assert_eq!(tick.blocks, [(AT, state("water"))], "{kelp}");
    }
}
