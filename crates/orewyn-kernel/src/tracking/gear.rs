//! Other items that plugins show on a player to some viewers
//! ([ADR-3727](../../../../docs/adr/ADR-3727-plugins-show-viewers-other-gear-on-a-player.md)).

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::sync::Arc;

use uuid::Uuid;

use super::outbox::Outbox;
use super::rules::{Rules, Subject};
use super::scene::Player;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{GEAR_SLOTS, ItemStack, index_of};
use crate::model::{EquipmentSlot, Equipped, Tracked};

/// The slots of a player that others see, the first of [`GEAR_SLOTS`].
const SLOTS: usize = 6;

/// What a plugin shows in one slot. Two compare by the number of the call that said so,
/// so that the last call wins.
#[derive(Debug, Clone)]
struct Shown {
    call: u64,
    stack: Option<Arc<ItemStack>>,
}

impl PartialEq for Shown {
    fn eq(&self, other: &Self) -> bool {
        self.call == other.call
    }
}

impl Eq for Shown {}

impl PartialOrd for Shown {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Shown {
    fn cmp(&self, other: &Self) -> Ordering {
        self.call.cmp(&other.call)
    }
}

/// What a viewer is shown of a player in place of its own items, by slot.
type Dressed = [Option<Shown>; SLOTS];

/// The rules of each slot, and what each viewer was last told.
#[derive(Debug, Default)]
pub(super) struct ShownGear {
    rules: [Rules<Option<Shown>>; SLOTS],
    calls: u64,
    told: BTreeMap<(EntityId, EntityId), Dressed>,
}

impl ShownGear {
    /// Sets the slots of `items`, or with `None` ends all of them; `false` when the plugin
    /// has no room for another player.
    pub(super) fn set(
        &mut self,
        plugin: &str,
        viewer: Option<Uuid>,
        subject: &Subject,
        items: Option<Vec<Equipped>>,
    ) -> bool {
        self.calls += 1;
        let call = self.calls;
        let Some(items) = items else {
            let mut room = true;
            // Every slot, also after one that had no room.
            for rules in &mut self.rules {
                room &= rules.set(plugin, viewer, subject, None);
            }
            return room;
        };
        items.into_iter().all(|(slot, stack)| {
            let stack = stack.map(Arc::new);
            let value = Some(Shown { call, stack });
            let rules = self.rules.get_mut(index_of(slot));
            rules.is_some_and(|r| r.set(plugin, viewer, subject, value))
        })
    }

    pub(super) fn drop_plugin(&mut self, plugin: &str) {
        for rules in &mut self.rules {
            rules.drop_plugin(plugin);
        }
    }
}

impl State {
    /// Puts what plugins show in place of the items that `out` tells, and tells each viewer
    /// what they began, changed or ended to show. A viewer never gets a withheld item.
    pub(super) fn show_gear_rules(&mut self, players: &[Player], out: &mut Outbox) {
        let dressed = self.dressed(players);
        let told = std::mem::take(&mut self.tracking.gear.told);
        for (&(viewer, player), now) in &dressed {
            let before = told.get(&(viewer, player));
            let before = before.filter(|_| !out.spawns(viewer, player));
            let shown = |slot: EquipmentSlot| now.get(index_of(slot)).is_some_and(Option::is_some);
            out.withhold(viewer, player, shown);
            let mut slots = Vec::new();
            for (index, (&slot, now)) in GEAR_SLOTS.iter().zip(now).enumerate() {
                let before = before.and_then(|b| b.get(index)?.as_ref());
                match now {
                    Some(now) if before != Some(now) => {
                        slots.push((slot, now.stack.as_deref().cloned()));
                    }
                    None if before.is_some() => slots.push(self.own_item(player, slot)),
                    _ => {}
                }
            }
            tell(out, viewer, player, slots);
        }
        // What ended for those who still see the player.
        for (&(viewer, player), before) in &told {
            let ended = !dressed.contains_key(&(viewer, player));
            if ended && self.watches(viewer, player) && !out.spawns(viewer, player) {
                let slots = GEAR_SLOTS.iter().zip(before);
                let slots = slots.filter(|(_, b)| b.is_some());
                let slots = slots.map(|(&slot, _)| self.own_item(player, slot));
                tell(out, viewer, player, slots.collect());
            }
        }
        self.tracking.gear.told = dressed;
    }

    /// The rules as they hold now between the viewers and the players that they see.
    fn dressed(&self, players: &[Player]) -> BTreeMap<(EntityId, EntityId), Dressed> {
        let mut dressed = BTreeMap::<_, Dressed>::new();
        for (index, rules) in self.tracking.gear.rules.iter().enumerate() {
            for (pair, shown) in self.resolve_rules(rules, players) {
                if self.watches(pair.0, pair.1)
                    && let Some(slot) = dressed.entry(pair).or_default().get_mut(index)
                {
                    *slot = shown;
                }
            }
        }
        dressed
    }

    fn watches(&self, viewer: EntityId, player: EntityId) -> bool {
        let world = self.members.get(&player);
        let tracker = world.and_then(|w| self.tracking.trackers.get(w));
        tracker.is_some_and(|t| t.watchers(player).contains(&viewer))
    }

    /// What the player itself has in `slot`.
    fn own_item(&self, player: EntityId, slot: EquipmentSlot) -> Equipped {
        let mut filled = self.tracking.bodies.filled(player).into_iter();
        let own = filled.find(|(s, _)| *s == slot);
        (slot, own.and_then(|(_, stack)| stack))
    }
}

fn tell(out: &mut Outbox, viewer: EntityId, player: EntityId, slots: Vec<Equipped>) {
    if !slots.is_empty() {
        let id = player.0;
        out.then(viewer, Tracked::Equipment { id, slots });
    }
}
