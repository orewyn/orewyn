//! What a player takes from a mob with the item in hand: shears, a brush, a bucket or a bowl
//! (the `mobInteract` of each in 26.4.1, and the shears of `Entity.interact`).
//!
//! `ponytail:` a brown mooshroom eats no flower, so its stew is never suspicious. Upgrade path:
//! the food of a mooshroom.

use super::sizes::living_size;
use crate::kernel::entity_acts::SHEAR;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{GameMode, Hand, SoundCategory};

pub(super) const SHEARS: &str = "minecraft:shears";
const BRUSH: &str = "minecraft:brush";
const BUCKET: &str = "minecraft:bucket";
const BOWL: &str = "minecraft:bowl";
/// What a brush costs for one scute.
const BRUSH_WEAR: u32 = 16;
/// How far from the eyes a player reaches a mob, and one in creative mode.
const REACH: f64 = 3.0;
const CREATIVE_REACH: f64 = 5.0;

impl State {
    /// The window slot and the name of the item that a player uses with `hand`.
    pub(crate) fn used_item(
        &mut self,
        player: EntityId,
        hand: Hand,
        queued: Option<u8>,
    ) -> Option<(usize, String)> {
        self.sync_held(player);
        let selected = queued.unwrap_or_else(|| self.inventory(player).selected);
        let slot = match hand {
            Hand::Main => 36 + usize::from(selected),
            Hand::Off => 45,
        };
        let held = self.inventory(player).own.get(slot)?.as_ref()?;
        Some((slot, held.kind.name.clone()))
    }

    /// Returns whether the item in the hand took something from the mob `target`.
    pub(crate) fn handwork(
        &mut self,
        player: EntityId,
        target: EntityId,
        hand: Hand,
        queued: Option<u8>,
    ) -> bool {
        if self.mode_of(player) == GameMode::Spectator {
            return false;
        }
        let Some((slot, item)) = self.used_item(player, hand, queued) else {
            return false;
        };
        let Some(e) = self.entities.all.get(&target) else {
            return false;
        };
        let Some(kind) = e.kind.info().map(|k| k.name) else {
            return false;
        };
        let milks = matches!(
            (item.as_str(), kind),
            (BUCKET, "cow" | "mooshroom" | "goat") | (BOWL, "mooshroom")
        );
        if !milks && item != SHEARS && item != BRUSH {
            return false;
        }
        let own = e.steered || e.owner.is_some() || e.wounds.is_dying();
        let (world, at, baby) = (e.world().clone(), e.position, e.life.is_baby());
        let scale = if baby { 0.5 } else { 1.0 };
        let (width, height, _) = living_size(kind).unwrap_or_default();
        let [width, height] = [width, height].map(|v| f64::from(v) * scale);
        let near = self.members.get(&player) == Some(&world)
            && self.reaches_mob(player, at, width, height);
        if own || !near || (milks && baby) {
            if milks {
                // The client has filled its vessel already.
                self.show_window(player);
            }
            return false;
        }
        let took = match item.as_str() {
            SHEARS => {
                let Some(loot) = self.shear_yield(target) else {
                    return false;
                };
                let asked = self.ask_plugins(SHEAR, |st| {
                    st.asking_shear(player, target, slot, loot.clone())
                });
                let Some(decided) = asked else {
                    return true;
                };
                let drops = decided.drops.unwrap_or(loot);
                self.shear_with(&world, target, SoundCategory::Player, drops);
                self.wear_used(player, slot, 1);
                true
            }
            BRUSH => {
                let took = self.brush(&world, target);
                if took {
                    self.wear_used(player, slot, BRUSH_WEAR);
                }
                took
            }
            BUCKET => {
                // The player's own sound, which their client played already.
                let goat = (kind == "goat")
                    .then(|| self.entities.all.get(&target))
                    .flatten();
                let name =
                    goat.map_or_else(|| "entity.cow.milk".to_owned(), |g| g.goat_sound("milk").0);
                let category = SoundCategory::Player;
                self.sound_near_but(Some(player), &world, at, &name, category, (1.0, 1.0));
                // Creative mode gets one bucket of milk, not one for every click.
                self.fill(player, slot, "minecraft:milk_bucket", true);
                true
            }
            _ => {
                // The mooshroom's sound, which everyone hears from the server.
                let neutral = SoundCategory::Neutral;
                self.sound_near(&world, at, "entity.mooshroom.milk", neutral, (1.0, 1.0));
                self.fill(player, slot, "minecraft:mushroom_stew", false);
                true
            }
        };
        if took {
            self.swing(player, hand);
        }
        took
    }

    /// Whether the player is near enough, which in creative mode is farther.
    pub(super) fn reaches_mob(
        &self,
        player: EntityId,
        at: [f64; 3],
        width: f64,
        height: f64,
    ) -> bool {
        let reach = if self.mode_of(player) == GameMode::Creative {
            CREATIVE_REACH
        } else {
            REACH
        };
        self.reaches_box_within(reach, player, at, width, height)
    }

    /// Costs the tool that was used durability, which creative mode spares.
    pub(crate) fn wear_used(&mut self, player: EntityId, slot: usize, cost: u32) {
        if self.mode_of(player) != GameMode::Creative {
            self.wear_slot(player, slot, cost);
            self.show_window(player);
        }
    }

    /// Gives `result` for one of the empty vessels in `slot`, as vanilla's
    /// `ItemUtils.createFilledResult`. Creative mode keeps the vessel, and with `once` gets
    /// no second `result`.
    fn fill(&mut self, player: EntityId, slot: usize, result: &str, once: bool) {
        let kind = self.inventories.data.table.get(result);
        let Some(filled) = kind.and_then(|k| ItemStack::new(k, 1)) else {
            return;
        };
        self.made_flow(&filled, crate::kernel::item_flow::Cause::Crafted);
        if self.mode_of(player) == GameMode::Creative {
            if !once {
                self.store_or_drop(player, filled);
            } else if self.count_items(player, Some(filled.kind.id)) == 0 {
                // What does not fit is lost, as in vanilla.
                let _ = self.store(player, filled);
            }
        } else {
            let _ = self.inventory(player).take_one(slot);
            match self.inventory(player).own.get_mut(slot) {
                Some(held) if held.is_none() => *held = Some(filled),
                _ => self.store_or_drop(player, filled),
            }
        }
        self.show_window(player);
    }
}
