//! What the boots do where a player stands: soul speed on soul blocks and frost walker
//! over water.

use orewyn_shared::world::behaviour::{BlockView as _, Pos};

use crate::kernel::blocks::write::Editor;
use crate::kernel::combat::Enchant;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::EquipmentSlot;

/// Vanilla's `soul_speed_blocks` tag.
// ponytail: a data pack cannot add to it. Upgrade path: read block tags.
const SOUL_BLOCKS: [&str; 2] = ["minecraft:soul_sand", "minecraft:soul_soil"];

impl State {
    /// One tick of the boots of a player.
    pub(super) fn tick_footing(&mut self, player: EntityId) {
        let Some(p) = self.activity.positions.get(&player).copied() else {
            return;
        };
        let worn = self.enchantments_in(player, EquipmentSlot::Feet);
        let on_ground = self.body(player).on_ground;
        let soul = worn.iter().any(|on| on.kind == Enchant::SoulSpeed);
        let below = block([p.x, p.y - 0.500_001, p.z]);
        let was = self.inventory(player).footing.soul;
        let stands = on_ground
            && self
                .block_name_at(player, below)
                .is_some_and(|name| SOUL_BLOCKS.contains(&name.as_str()));
        // A jump over soul sand keeps the speed until it lands.
        let soul = soul && (stands || (was && !on_ground));
        self.inventory(player).footing.soul = soul;

        let data = self.player_settings.combat.clone();
        let radius =
            data.and_then(|d| worn.iter().find_map(|&on| d.enchantments.freeze_radius(on)));
        let Some(radius) = radius else {
            self.inventory(player).footing.frozen_at = None;
            return;
        };
        let at = block([p.x, p.y, p.z]);
        if on_ground && self.inventory(player).footing.frozen_at != Some(at) {
            self.inventory(player).footing.frozen_at = Some(at);
            self.freeze_water(player, [p.x, p.y, p.z], radius);
        }
    }

    /// Turns the still water around the feet that has air above into frosted ice.
    fn freeze_water(&mut self, player: EntityId, [x, y, z]: [f64; 3], radius: f64) {
        let Some(world) = self.members.get(&player) else {
            return;
        };
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let Some(registry) = chunks.registry() else {
            return;
        };
        let (Some(water), Some(ice)) = (
            registry.state_id_or_default("minecraft:water", &[]),
            registry.state_id_or_default("minecraft:frosted_ice", &[]),
        ) else {
            return;
        };
        let changed = self.blocks.changed.entry(world.clone()).or_default();
        let mut editor = Editor::new(chunks, changed);
        let [cx, cy, cz] = block([x, y - 1.0, z]);
        #[expect(clippy::cast_possible_truncation, reason = "at most 16")]
        let reach = radius.ceil() as i32;
        for bx in cx - reach..=cx + reach {
            for bz in cz - reach..=cz + reach {
                let (dx, dz) = (f64::from(bx) + 0.5 - x, f64::from(bz) + 0.5 - z);
                let pos: Pos = [bx, cy, bz];
                let above = editor.state([bx, cy + 1, bz]);
                let open =
                    above.is_some_and(|s| editor.chunks.registry().is_some_and(|r| r.is_air(s)));
                if dx.mul_add(dx, dz * dz) < radius * radius
                    && open
                    && editor.state(pos) == Some(water)
                    && !self.activity.inside(&self.members, world, pos)
                {
                    editor.set(pos, ice, true);
                    // It starts to melt.
                    editor.chunks.tick_after_update(pos);
                }
            }
        }
    }
}

/// The block that holds a point.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a block coordinate; saturates"
)]
fn block(at: [f64; 3]) -> Pos {
    at.map(|v| v.floor() as i32)
}
