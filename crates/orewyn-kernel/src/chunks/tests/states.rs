use orewyn_shared::world::BlockRegistry;
use orewyn_shared::world::behaviour::{
    BlockBehaviour, BlockView, Builds, Placed, Placement, Pos, Side, Stamps, TakesHits, Traits,
};

use super::{Arc, Providers, WorldChunks, settings, world};
use crate::kernel::chunks::Reprovided;

const REPORT: &str = r#"{
    "minecraft:air": { "states": [{ "id": 0, "default": true }] },
    "minecraft:water": { "states": [{ "id": 1, "default": true }] },
    "minecraft:oak_slab": { "states": [
        { "id": 2, "properties": { "waterlogged": "true" } },
        { "id": 3, "default": true, "properties": { "waterlogged": "false" } }
    ] },
    "other:block": { "states": [{ "id": 4, "default": true }] }
}"#;

/// Claims the vanilla blocks; its blocks are as hard as the number that it holds.
struct Hard(f32);

impl Builds for Hard {}
impl Stamps for Hard {}
impl TakesHits for Hard {}
impl orewyn_shared::world::behaviour::Weathers for Hard {}

impl BlockBehaviour for Hard {
    fn claims(&self, block: &str) -> bool {
        block.starts_with("minecraft:")
    }

    fn place(&self, _: &dyn BlockView, _: &Placement<'_>) -> Placed {
        Placed::NotMine
    }

    fn update_shape(&self, _: &dyn BlockView, _: Pos, state: u32, _: Side, _: u32) -> u32 {
        state
    }

    fn fluid_of(&self, state: u32) -> Option<&'static str> {
        matches!(state, 1 | 2).then_some("minecraft:water")
    }

    fn traits(&self, _: u32) -> Traits {
        Traits {
            hardness: self.0,
            needs_tool: false,
            full_cube: true,
            blocks_motion: true,
            fluid: false,
            leaves: false,
            replaceable: false,
            conductor: false,
        }
    }
}

fn hardness(w: &WorldChunks, state: u32) -> Option<f32> {
    w.traits(state).map(|t| t.hardness)
}

#[test]
fn a_state_is_answered_for_by_its_number_until_a_reload_replaces_the_provider() {
    let old: Arc<dyn BlockBehaviour> = Arc::new(Hard(1.0));
    let providers = Providers {
        blocks: vec![Arc::clone(&old)],
        ..Providers::default()
    };
    let mut settings = settings();
    settings.blocks = BlockRegistry::from_report(REPORT).ok().map(Arc::new);
    let mut w = world(providers, settings);

    assert_eq!(hardness(&w, 3), Some(1.0));
    assert!(w.behaviour(4).is_none() && w.behaviour(5).is_none());
    assert_eq!(w.water(), Some(1));
    assert!(w.is_water(1) && !w.is_water(2));
    assert!(w.holds_water(1) && w.holds_water(2) && !w.holds_water(3));
    assert_eq!((w.dried(2), w.dried(3), w.dried(1)), (3, 3, 1));

    let new: Arc<dyn BlockBehaviour> = Arc::new(Hard(2.0));
    let reprovided = Reprovided {
        blocks: vec![(old, new)],
        ..Reprovided::default()
    };
    reprovided.take(&mut w.providers);
    w.find_states();
    assert_eq!(hardness(&w, 3), Some(2.0));
}
