//! Placing blocks with the held item.

use loam_model::{Face, Hand, UseOnBlock};
use loam_world::behaviour::{BlockView, Placed, Placement, Pos, Side};

use super::write::Editor;
use crate::store::EntityId;
use crate::tick::State;

/// Half the width and the height of a standing player.
const HALF_WIDTH: f64 = 0.3;
const HEIGHT: f64 = 1.8;

pub(super) const fn side(face: Face) -> Side {
    match face {
        Face::Down => Side::Down,
        Face::Up => Side::Up,
        Face::North => Side::North,
        Face::South => Side::South,
        Face::West => Side::West,
        Face::East => Side::East,
    }
}

impl State {
    pub(super) fn place(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        item: Option<i32>,
    ) -> Result<(), String> {
        // ponytail: only the main hand places. Upgrade path: the off hand with the inventory.
        if used.hand != Hand::Main {
            return Ok(());
        }
        let Some(item) = item else {
            return Ok(());
        };
        self.may_build(player, used.block)?;
        let item = self.worlds.item_name(item).ok_or("no such item")?;
        let at = self
            .parts
            .positions
            .get(&player)
            .ok_or("the player is nowhere")?;
        let placement = Placement {
            item: &item,
            against: used.block,
            face: side(used.face),
            cursor: used.cursor,
            yaw: at.yaw,
            pitch: at.pitch,
        };
        let states = self.placed_states(player, &placement)?;
        self.put(player, &states)
    }

    /// Asks the providers in turn what the item places.
    fn placed_states(
        &self,
        player: EntityId,
        placement: &Placement<'_>,
    ) -> Result<Vec<(Pos, u32)>, String> {
        let chunks = self
            .members
            .get(&player)
            .and_then(|w| self.chunks.get(w))
            .ok_or("this world has no blocks")?;
        for provider in &chunks.providers.blocks {
            match provider.place(chunks, placement) {
                Placed::NotMine => {}
                Placed::Refused => return Err("the block cannot go there".to_owned()),
                Placed::Blocks(states) => return Ok(states),
            }
        }
        // An item that places no block does nothing here.
        Ok(Vec::new())
    }

    fn put(&mut self, player: EntityId, states: &[(Pos, u32)]) -> Result<(), String> {
        let world = self.members.get(&player).ok_or("the player is nowhere")?;
        let chunks = self
            .chunks
            .get_mut(world)
            .ok_or("this world has no blocks")?;
        for (pos, state) in states {
            chunks.state(*pos).ok_or("outside the loaded world")?;
            let full = chunks.traits(*state).is_some_and(|t| t.full_cube);
            if full && self.parts.inside(&self.members, world, *pos) {
                return Err("a player is in the way".to_owned());
            }
        }
        let changed = self.blocks.changed.entry(world.clone()).or_default();
        let mut editor = Editor { chunks, changed };
        for (pos, state) in states {
            editor.set(*pos, *state, true);
        }
        Ok(())
    }
}

impl crate::partition::Partitions {
    /// Whether a player of the world stands in the block at `pos`.
    ///
    /// `ponytail:` the whole cube and a standing player. Upgrade path: the collision shapes of
    /// 0.2.0.
    fn inside(
        &self,
        members: &std::collections::BTreeMap<EntityId, String>,
        world: &str,
        [x, y, z]: Pos,
    ) -> bool {
        let overlaps = |low: f64, high: f64, block: i32| {
            let block = f64::from(block);
            low < block + 1.0 && high > block
        };
        self.positions.iter().any(|(e, p)| {
            members.get(e).is_some_and(|w| w == world)
                && overlaps(p.x - HALF_WIDTH, p.x + HALF_WIDTH, x)
                && overlaps(p.y, p.y + HEIGHT, y)
                && overlaps(p.z - HALF_WIDTH, p.z + HALF_WIDTH, z)
        })
    }
}
