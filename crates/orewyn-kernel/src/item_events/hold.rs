//! Holding an act back, and raising its event.

use crate::model::item::ItemStack;

use super::{ASK_AGAIN, Asked, CONSUME, DAMAGE, DROP, DropFrom, Intent, PICKUP};
use crate::kernel::events::chain::New;
use crate::kernel::events::wire::{Body, ItemActKind, ItemCall};
use crate::kernel::hunger::Eating;
use crate::kernel::inventory::packed;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    pub(crate) fn hold_drop(&mut self, player: EntityId, item: &str, count: u8, from: DropFrom) {
        self.hold_item(player, item, count, ItemActKind::Drop, Intent::Drop(from));
    }

    pub(crate) fn hold_consume(&mut self, player: EntityId, item: &str, eating: Eating) {
        self.hold_item(
            player,
            item,
            1,
            ItemActKind::Consume,
            Intent::Consume(eating),
        );
    }

    /// Whether a player was refused this item entity a moment ago.
    pub(crate) fn refused_pickup(&self, player: EntityId, entity: EntityId) -> bool {
        let refused = &self.inventories.asked.refused;
        refused
            .get(&(entity, player))
            .is_some_and(|&at| self.tick < at)
    }

    /// Holds back the pickup of an item entity, unless one waits already.
    pub(crate) fn hold_pickup(
        &mut self,
        player: EntityId,
        entity: EntityId,
        item: &str,
        count: u8,
    ) {
        if !self.inventories.asked.picking.insert(entity) {
            return;
        }
        let intent = Intent::Pickup(entity);
        self.hold_item(player, item, count, ItemActKind::Pickup, intent);
    }

    /// Holds back the durability that a thrown trident is about to lose. It flies unworn until
    /// the plugins allow it.
    pub(crate) fn hold_thrown_damage(
        &mut self,
        player: EntityId,
        entity: EntityId,
        stack: &ItemStack,
        cost: u32,
    ) {
        let act = ItemActKind::Damage {
            damage: cost,
            breaks: false,
        };
        let intent = Intent::ThrownDamage { entity, cost };
        self.hold_item(player, &stack.kind.name, 1, act, intent);
    }

    /// Holds back the durability that a stack in a slot of the inventory is about to lose.
    pub(crate) fn hold_damage(
        &mut self,
        player: EntityId,
        slot: usize,
        stack: ItemStack,
        cost: u32,
    ) {
        // Two wears of one tick may break what neither breaks alone.
        let pending: u32 = self
            .inventories
            .asked
            .held
            .values()
            .filter(|a| a.player == player)
            .filter_map(|a| match &a.intent {
                Intent::Damage {
                    stack: held, cost, ..
                } if *held == stack => Some(*cost),
                _ => None,
            })
            .sum();
        let after = stack.damage.saturating_add(pending).saturating_add(cost);
        let act = ItemActKind::Damage {
            damage: cost,
            breaks: after >= stack.kind.max_damage,
        };
        let (name, count) = (stack.kind.name.clone(), stack.count);
        let intent = Intent::Damage { stack, slot, cost };
        self.hold_item(player, &name, count, act, intent);
    }

    pub(crate) fn pickup_refused(&mut self, player: EntityId, entity: EntityId) {
        let tick = self.tick;
        let refused = &mut self.inventories.asked.refused;
        refused.retain(|_, at| *at > tick);
        refused.insert((entity, player), tick + ASK_AGAIN);
    }

    fn hold_item(
        &mut self,
        player: EntityId,
        item: &str,
        count: u8,
        act: ItemActKind,
        intent: Intent,
    ) {
        let events = &mut self.inventories.asked;
        let ticket = events.next.take();
        events.new.push(ticket);
        let asked = Asked {
            player,
            item: item.to_owned(),
            count,
            act,
            intent,
        };
        events.held.insert(ticket, asked);
    }

    fn packed_stack(&self, player: EntityId, slot: usize) -> Vec<u8> {
        let held = self.inventories.players.get(&player);
        let stack = held.and_then(|i| i.own.get(slot)?.as_ref());
        packed(stack.map(|s| (0, s)))
    }

    /// The events of what was held back since the last raise, in that order.
    pub(crate) fn item_events(&mut self) -> Vec<New> {
        std::mem::take(&mut self.inventories.asked.new)
            .into_iter()
            .filter_map(|ticket| {
                let asked = self.inventories.asked.held.get(&ticket)?;
                // Who left since gets no event, and no handle again.
                if !self.members.contains_key(&asked.player) {
                    self.inventories.asked.forget(ticket);
                    return None;
                }
                let (player, item, count, act) =
                    (asked.player, asked.item.clone(), asked.count, asked.act);
                let event = match act {
                    ItemActKind::Drop => DROP,
                    ItemActKind::Pickup => PICKUP,
                    ItemActKind::Consume => CONSUME,
                    ItemActKind::Damage { .. } => DAMAGE,
                };
                let stack = match &asked.intent {
                    Intent::Consume(eating) => self.packed_stack(player, eating.slot),
                    _ => Vec::new(),
                };
                Some(New {
                    event: event.to_owned(),
                    world: self.members.get(&player).cloned().unwrap_or_default(),
                    body: Body::Item(ItemCall {
                        player: self.handles.ensure(player),
                        item,
                        count,
                        act,
                        stack,
                        ticket,
                    }),
                    reply: None,
                })
            })
            .collect()
    }
}
