//! What a mob that eats grass does to its world and itself, as `EatBlockGoal` and
//! `Sheep.ate` of 26.4.1. With the game rule `mob_griefing` off the blocks stay.

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::behaviour::{BlockView, Effect, Pos};
use orewyn_shared::world::game_rules::MOB_GRIEFING;
use orewyn_shared::world::mobs::Graze;

use super::shearing::SHORN;
use crate::kernel::blocks::effects::Cue;
use crate::kernel::blocks::write::Editor;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::drops::block_of;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::MetadataValue;

/// The entity event of a head that goes down to the grass.
const EATS: i8 = 10;
/// The level event of a block that breaks, with the state that it had.
const BROKEN: i32 = 2001;
/// The seconds that a bite takes off the growing of a baby.
const GROWTH: i32 = 60;

/// What there is to eat for a mob with its feet in a block.
pub(super) enum Food {
    /// The plant that it stands in.
    Plant,
    /// The grass block below, whose state this is.
    Turf(u32),
}

pub(super) fn food(
    chunks: &WorldChunks,
    tags: &BTreeMap<String, BTreeSet<String>>,
    [x, y, z]: Pos,
) -> Option<Food> {
    let registry = chunks.registry()?;
    let name = |pos| {
        let state = chunks.state(pos)?;
        Some((state, registry.block_name(state)?))
    };
    let edible = tags.get("minecraft:edible_for_sheep");
    if name([x, y, z]).is_some_and(|(_, n)| edible.is_some_and(|e| e.contains(n))) {
        return Some(Food::Plant);
    }
    let (state, below) = name([x, y - 1, z])?;
    (below == "minecraft:grass_block").then_some(Food::Turf(state))
}

impl State {
    /// One step of the eating of the mob `id`.
    pub(super) fn graze(&mut self, id: EntityId, step: Graze) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let (world, pos) = (e.world().clone(), block_of(e.position));
        match step {
            Graze::Starts => self.tracking.status(world, id, EATS),
            Graze::Bites => {
                if self.take_grass(&world, pos) {
                    self.fed_on_grass(id);
                }
            }
        }
    }

    /// Takes the grass at `pos`. Returns whether there was any.
    fn take_grass(&mut self, world: &str, pos: Pos) -> bool {
        let griefs = self.rules_of(world).bool(MOB_GRIEFING);
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        let Some(chunks) = self.chunks.get_mut(world) else {
            return false;
        };
        let Some(food) = food(chunks, &self.commands.block_tags, pos) else {
            return false;
        };
        if !griefs {
            return true;
        }
        match food {
            Food::Plant => Editor::new(chunks, changed).remove_broken(pos),
            Food::Turf(grass) => {
                let [x, y, z] = pos;
                let below = [x, y - 1, z];
                let dirt = chunks
                    .registry()
                    .and_then(|r| r.state_id_or_default("minecraft:dirt", &[]));
                if let Some(dirt) = dirt {
                    let effect = Effect::Level {
                        event: BROKEN,
                        data: i32::try_from(grass).unwrap_or_default(),
                    };
                    changed.cues.push(Cue::new(below, effect));
                    Editor::new(chunks, changed).set(below, dirt, false);
                }
            }
        }
        true
    }

    /// A shorn sheep has its wool again, and a lamb is nearer to being grown.
    fn fed_on_grass(&mut self, id: EntityId) {
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        e.life.age_up(GROWTH);
        let worn = e.metadata.iter().find(|(i, _)| *i == SHORN.0);
        if let Some((_, MetadataValue::Byte(wool))) = worn
            && wool & SHORN.1 != 0
        {
            let wool = MetadataValue::Byte(wool & !SHORN.1);
            e.describe(vec![(SHORN.0, wool)]);
        }
    }
}
