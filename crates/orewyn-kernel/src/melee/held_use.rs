//! Items that are held in use for a while: the goat horn and the spyglass
//! ([ADR-0685](../../../../docs/adr/ADR-0685-held-item-uses-and-cooldowns.md)).

use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{Instrument, InstrumentRef, ItemStack};
use crate::model::{Deed, DeedItem, GameMode, Hand, PlayerCommand, SoundCategory};

const GOAT_HORN: &str = "minecraft:goat_horn";
const SPYGLASS: &str = "minecraft:spyglass";
/// The most ticks that vanilla lets a spyglass be looked through.
const SPYGLASS_TICKS: u64 = 1200;

/// An item that a player holds in use.
#[derive(Debug, Clone, Copy)]
pub(super) struct HeldUse {
    hand: Hand,
    hotbar: u8,
    item: &'static str,
    until: u64,
}

impl State {
    /// The player uses the item in a hand. Returns whether it is one that is held in use.
    pub(crate) fn start_held_use(&mut self, player: EntityId, hand: Hand, hotbar: u8) -> bool {
        let Some(stack) = self.held_in(player, hand, hotbar) else {
            return false;
        };
        let item = match stack.kind.name.as_str() {
            GOAT_HORN => GOAT_HORN,
            SPYGLASS => SPYGLASS,
            _ => return false,
        };
        // One whose item was switched away since the last tick is over.
        if self.held_use_hand(player).is_none() {
            self.end_held_use(player);
        }
        let tick = self.tick;
        let spectator = self.game_mode(player) == GameMode::Spectator;
        let cooling = self.cooling(player, item);
        let fighter = self.fighter(player);
        if spectator || cooling || fighter.held_use.is_some() {
            return true;
        }
        // The client let go while a plugin still decided on the use.
        let released = fighter.hunger.released;
        let Some(ticks) = self.begin_held_use(player, item, &stack) else {
            return true;
        };
        self.used(player, item);
        if !released {
            self.fighter(player).held_use = Some(HeldUse {
                hand,
                hotbar,
                item,
                until: tick + ticks,
            });
        }
        true
    }

    /// What the start of a use does. Returns how many ticks the use lasts.
    fn begin_held_use(
        &mut self,
        player: EntityId,
        item: &'static str,
        stack: &ItemStack,
    ) -> Option<u64> {
        if item == SPYGLASS {
            self.spyglass_sound(player, "item.spyglass.use");
            return Some(SPYGLASS_TICKS);
        }
        let instrument = self.instrument_of(stack)?;
        let (sound, range) = (&instrument.sound, instrument.range);
        self.sound_of_player(player, sound, SoundCategory::Record, range);
        self.cool_down(player, item, instrument.ticks);
        Some(u64::from(instrument.ticks))
    }

    /// Whether the player cannot use `item` yet.
    pub(crate) fn cooling(&mut self, player: EntityId, item: &str) -> bool {
        let tick = self.tick;
        let cooldowns = &self.fighter(player).cooldowns;
        cooldowns.get(item).is_some_and(|&until| tick < until)
    }

    /// The player cannot use `item` for `ticks`, and its client draws that.
    pub(crate) fn cool_down(&mut self, player: EntityId, item: &'static str, ticks: u32) {
        let until = self.tick + u64::from(ticks);
        self.fighter(player).cooldowns.insert(item, until);
        let command = PlayerCommand::Cooldown(item.to_owned(), ticks);
        self.send_command(player, command);
    }

    /// What a horn plays: its own component, or else that of its item.
    fn instrument_of(&self, stack: &ItemStack) -> Option<Instrument> {
        let data = &self.inventories.data;
        let format = data.format.as_ref();
        let own = format
            .filter(|_| !stack.components.is_empty())
            .and_then(|f| f.instrument(&stack.components));
        let name = match own {
            Some(InstrumentRef::Inline(instrument)) => return Some(instrument),
            Some(InstrumentRef::Named(name)) => name,
            None => stack.kind.instrument.clone()?,
        };
        data.instruments.get(&name).cloned()
    }

    /// A sound where the player is, to the others: its own client plays it itself.
    fn spyglass_sound(&mut self, player: EntityId, name: &str) {
        let at = self.activity.positions.get(&player).map(Position::block);
        let (Some(at), Some(world)) = (at, self.members.get(&player).cloned()) else {
            return;
        };
        let category = SoundCategory::Player;
        self.sound_near_but(Some(player), &world, at, name, category, (1.0, 1.0));
    }

    /// The hand of the goat horn or spyglass that the player uses and still holds.
    pub(crate) fn held_use_hand(&self, player: EntityId) -> Option<Hand> {
        let used = self.melee.fighters.get(&player)?.held_use?;
        let held = self.still_held(player, used.hand, used.hotbar);
        held.is_some_and(|item| item == used.item)
            .then_some(used.hand)
    }

    /// The client let go: the use ends as when its time is up.
    pub(crate) fn release_held_use(&mut self, player: EntityId) {
        if self.held_use_hand(player).is_some() {
            let used = self.fighter(player).held_use;
            if used.is_some_and(|u| u.item == SPYGLASS) {
                self.spyglass_sound(player, "item.spyglass.stop_using");
            }
        }
        self.end_held_use(player);
    }

    /// The player no longer uses the item.
    pub(crate) fn end_held_use(&mut self, player: EntityId) {
        self.fighter(player).held_use = None;
    }

    /// One tick of every held use: a switch to another item ends it, and so does its time.
    pub(crate) fn tick_held_uses(&mut self) {
        let users: Vec<(EntityId, HeldUse)> = self
            .players
            .values()
            .filter_map(|&p| Some((p, self.melee.fighters.get(&p)?.held_use?)))
            .collect();
        for (player, used) in users {
            if self.held_use_hand(player).is_none() {
                self.end_held_use(player);
            } else if self.tick >= used.until {
                self.release_held_use(player);
            } else {
                self.using_deed(player, used.item);
            }
        }
    }

    /// Tells the player's advancements of one more tick of the use of `item`.
    fn using_deed(&mut self, player: EntityId, item: &str) {
        // The ray is cast only for who has advancements to earn with it.
        if !self.advancements.contains_key(&player) {
            return;
        }
        let looking_at = (item == SPYGLASS)
            .then(|| self.seen_through(player))
            .flatten();
        let item = DeedItem {
            name: item.to_owned(),
            count: 1,
            ..DeedItem::default()
        };
        self.deed(player, || Deed::UsingItem { item, looking_at });
    }
}
