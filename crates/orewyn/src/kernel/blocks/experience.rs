//! The experience that breaking a block gives, as orbs
//! ([ADR-0425](../../../../../docs/adr/ADR-0425-block-experience-is-a-table-in-the-loot-book.md)).

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::game_rules::BLOCK_DROPS;
use orewyn_shared::world::ticks::TickRandom;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::GameMode;

/// Keeps the draws apart from others at the same place and tick.
const SALT: u64 = 0x0E99;

impl State {
    /// The points that the block of `state` at `pos` gives. `by` is the player who broke it,
    /// if one did, and whether with what they hold. None while the game rule turns block
    /// drops off.
    pub(crate) fn block_experience(
        &mut self,
        world: &str,
        pos: Pos,
        state: u32,
        by: Option<(EntityId, bool)>,
    ) -> u32 {
        let rules = self.rules.of(&self.commands.rules, &self.cfg, world);
        if !rules.bool(BLOCK_DROPS) {
            return 0;
        }
        let registry = self.chunks.get(world).and_then(|c| c.registry());
        let (Some(book), Some(registry)) = (self.worlds.loot_book(), registry) else {
            return 0;
        };
        let (Some(block), Some(info)) = (registry.block_name(state), registry.state(state)) else {
            return 0;
        };
        let properties: Vec<(&str, &str)> =
            info.properties.iter().map(|(k, v)| (&**k, &**v)).collect();
        let Some(gives) = book.block_experience(block, &properties) else {
            return 0;
        };
        let mode = by.map(|(p, _)| self.game_mode(p));
        let spared = matches!(mode, None | Some(GameMode::Creative | GameMode::Spectator));
        if gives.player_only && spared {
            return 0;
        }
        if gives.enchantable && by.is_some_and(|(p, held)| held && self.holds_silk_touch(p)) {
            return 0;
        }
        let [x, y, z] = pos.map(|c| i64::from(c).cast_unsigned());
        let mut random = TickRandom::new(&[self.tick, SALT, x, y, z]);
        let mut below = |bound: u32| {
            let draw = random.next_u64() % u64::from(bound.max(1));
            u32::try_from(draw).unwrap_or_default()
        };
        gives.least + below(gives.spread[0]) + below(gives.spread[1])
    }

    fn holds_silk_touch(&self, player: EntityId) -> bool {
        let held = self.inventories.players.get(&player).and_then(|i| i.held());
        let Some(data) = &self.player_settings.combat else {
            return false;
        };
        let on = held.map(|h| self.enchantments_of(h)).unwrap_or_default();
        on.into_iter()
            .any(|e| data.enchantments.takes_block_experience(e))
    }

    /// Drops the orbs of a broken block, from its middle.
    pub(crate) fn drop_experience(&mut self, world: &str, [x, y, z]: Pos, points: u32) {
        let middle = [x, y, z].map(|c| f64::from(c) + 0.5);
        self.award_experience(world, middle, points);
    }
}
