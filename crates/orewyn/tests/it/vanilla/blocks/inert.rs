//! What the kernel passes over: a state that the provider calls inert answers no update.

use orewyn_shared::world::behaviour::{BlockBehaviour, Side};

use super::world::Rules;

/// Air is inert, and gives the same answer as no update at all, among blocks that make others
/// react: water, lava, fire, a sponge and gravel.
#[test]
fn an_inert_state_answers_no_update() {
    let rules = Rules::load();
    let blocks = &rules.blocks;
    let air = ["air", "cave_air", "void_air"].map(|name| rules.state(name));
    assert!(air.iter().all(|&state| blocks.is_inert(state)));
    assert!(!blocks.is_inert(rules.state("stone")));
    let pos = [0, 70, 0];
    let around = [
        "water",
        "lava",
        "fire",
        "sponge",
        "wet_sponge",
        "gravel",
        "torch",
    ];
    for neighbour in around {
        for side in Side::SHAPE_ORDER {
            let view = rules.world(&[(side.from(pos), neighbour)]);
            let other = rules.state(neighbour);
            for state in air {
                assert_eq!(
                    blocks.neighbour_changed(&view, pos, state, side.from(pos)),
                    []
                );
                assert_eq!(blocks.update_shape(&view, pos, state, side, other), state);
                assert_eq!(blocks.tick_after_update(&view, pos, state), None);
                assert_eq!(blocks.fluid_of(state), None);
            }
        }
    }
}
