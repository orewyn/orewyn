//! The screen of an anvil: its name field, what it costs and how the block wears out
//! ([ADR-0490](../../../../../../docs/adr/ADR-0490-the-anvil.md)).

pub(crate) mod rules;

pub(crate) use rules::{Inputs, forge};

use orewyn_shared::world::anvil::{AnvilBook, worn};
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::behaviour::{BlockView, Effect};
use orewyn_shared::world::ticks::TickRandom;

use crate::model::GameMode;
use crate::model::item::{Forged, ItemStack};

use super::container::Kind;
use super::layout::Open;
use crate::kernel::blocks::effects::Cue;
use crate::kernel::events::wire::ExperienceCause;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::plugin::BlockHook;

/// The longest name, as vanilla counts it.
const MAX_NAME: usize = 50;
/// The chance that a use wears the anvil.
const WEAR: u64 = 12;
/// The level events of an anvil that breaks and one that is used.
const BROKEN: i32 = 1029;
const USED: i32 = 1030;

/// What an anvil asks of the game to work a stack.
pub(in crate::kernel::inventory) type Forge = Box<dyn Fn(&ItemStack, Option<&ItemStack>) -> Forged>;

impl State {
    /// The anvil that `open` shows, if it is one, with the level of the player: the plugin's
    /// if the block is claimed, else that of the rules.
    pub(super) fn anvil_forge(
        &mut self,
        player: EntityId,
        open: Option<&Open>,
    ) -> Option<(Forge, u32)> {
        let open = open.filter(|o| o.kind == Kind::Anvil)?;
        let forge = match self.works(open, BlockHook::Forge) {
            Some(owner) => self.claimed_forge(player, open, owner),
            None if self.cfg.parts.on(crate::plugin::Part::Crafting) => self.ruled_forge(player),
            None => return None,
        };
        Some((forge, self.spendable_levels(player)))
    }

    fn ruled_forge(&mut self, player: EntityId) -> Forge {
        let creative = self.game_mode(player) == GameMode::Creative;
        let name = self.inventory(player).anvil_name.clone();
        let data = std::sync::Arc::clone(&self.inventories.data);
        let book = self.worlds.loot_book();
        Box::new(move |input, addition| {
            let Some(format) = data.format.as_deref() else {
                return Forged::default();
            };
            let on = Inputs {
                input,
                addition,
                name: &name,
                creative,
            };
            forge(format, book.as_deref().map(|b| -> &dyn AnvilBook { b }), on)
        })
    }

    /// The player typed in the name field of an anvil.
    pub(crate) fn name_anvil_item(&mut self, player: EntityId, name: &str) {
        let inventory = self.inventory(player);
        let at_anvil = inventory
            .open
            .as_ref()
            .is_some_and(|o| o.kind == Kind::Anvil);
        if !at_anvil || name.chars().count() > MAX_NAME || inventory.anvil_name == name {
            return;
        }
        name.clone_into(&mut inventory.anvil_name);
        self.show_window(player);
    }

    /// The player pays the levels of what was taken, and the anvil may wear.
    /// Nothing happens for a click that took nothing from an anvil.
    pub(super) fn anvil_used(&mut self, player: EntityId, open: Option<&Open>, paid: Option<u32>) {
        let (Some(open), Some(levels)) = (open, paid) else {
            return;
        };
        if levels > 0 {
            let paid = -i64::from(levels);
            self.change_experience(player, paid, true, ExperienceCause::Anvil);
        }
        let creative = self.game_mode(player) == GameMode::Creative;
        let [x, y, z] = open.used.map(|v| i64::from(v).cast_unsigned());
        let mut random = TickRandom::new(&[self.tick, x, y, z, player.0]);
        let wears = !creative && random.next_u64() % 100 < WEAR;
        let event = if wears && self.wear_anvil(&open.world, open.used) {
            BROKEN
        } else {
            USED
        };
        let effect = Effect::Level { event, data: 0 };
        self.play(&open.world, vec![Cue::new(open.used, effect)]);
        if event == BROKEN {
            self.close_screen(player, true);
        }
    }

    /// The anvil at `pos` gets one step worse; `true` when it breaks.
    fn wear_anvil(&mut self, world: &str, pos: Pos) -> bool {
        let Some(chunks) = self.chunks.get(world) else {
            return false;
        };
        let (Some(registry), Some(state)) = (chunks.registry(), chunks.state(pos)) else {
            return false;
        };
        let (Some(name), Some(info)) = (registry.block_name(state), registry.state(state)) else {
            return false;
        };
        let worn = worn(name);
        let properties: Vec<(&str, &str)> =
            info.properties.iter().map(|p| (&*p.0, &*p.1)).collect();
        let next = match worn {
            Some(next) => registry.state_id(next, &properties),
            None => registry.state_id("minecraft:air", &[]),
        };
        if let Some(next) = next {
            self.write_blocks(world, &[(pos, next)], true);
        }
        worn.is_none()
    }
}
