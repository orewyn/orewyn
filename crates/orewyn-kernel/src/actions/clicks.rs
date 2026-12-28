//! What one click or one slot switch of a client holds together while plugins decide it, and
//! what a click shows of the world.

use crate::model::{ClientAction, Dig, Face, Hand};

use crate::kernel::events::wire::ClickFacts;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::PlayerCommand;

use super::{Actions, Queued};

/// Ticks within which a use of an item is the rest of a click on a block or an entity: a
/// client sends both at once, and waits four ticks before it clicks again.
const SAME_CLICK: u64 = 2;

/// The held slot switches of a player that wait.
#[derive(Debug, Default)]
pub(crate) struct SlotWait {
    waiting: u32,
    refused: bool,
}

/// A click on a block or an entity.
#[derive(Debug)]
pub(crate) struct Click {
    tick: u64,
    refused: bool,
}

impl Actions {
    /// Notes a click, so that the use of the item that follows it is known to be its rest.
    pub(super) fn clicked(&mut self, player: EntityId, action: &ClientAction, tick: u64) {
        let hand = match action {
            ClientAction::UseOnBlock(u) => u.hand,
            ClientAction::UseEntity { hand, .. } => *hand,
            _ => return,
        };
        let click = Click {
            tick,
            refused: false,
        };
        self.clicks.insert((player, hand), click);
    }

    fn after_click(&self, player: EntityId, hand: Hand, tick: u64) -> bool {
        let click = self.clicks.get(&(player, hand));
        click.is_some_and(|c| tick < c.tick + SAME_CLICK)
    }

    pub(super) fn refuse_click(&mut self, player: EntityId, hand: Hand) {
        if let Some(click) = self.clicks.get_mut(&(player, hand)) {
            click.refused = true;
        }
    }

    pub(super) fn click_refused(&self, player: EntityId, hand: Hand) -> bool {
        self.clicks.get(&(player, hand)).is_some_and(|c| c.refused)
    }

    pub(crate) fn slot_waits(&self, player: EntityId) -> bool {
        self.slots.contains_key(&player)
    }

    /// Whether an action takes its turn in the queue: a plugin watches it, or it waits
    /// behind what waits already, as it uses the slot that is being switched or is the rest
    /// of a click that is being decided.
    pub(super) fn queues(
        &self,
        watched: bool,
        player: EntityId,
        action: &ClientAction,
        tick: u64,
    ) -> bool {
        let uses_slot = matches!(
            action,
            ClientAction::Dig(_)
                | ClientAction::UseOnBlock(_)
                | ClientAction::UseItem(_)
                | ClientAction::UseEntity { .. }
                | ClientAction::Attack { .. }
                | ClientAction::SwapHands
        );
        let waits_for_click = match action {
            ClientAction::UseItem(u) if self.after_click(player, u.hand, tick) => {
                self.pending.iter().any(|q| {
                    q.player == player
                        && matches!(q.action, ClientAction::UseOnBlock(b) if b.hand == u.hand)
                })
            }
            _ => false,
        };
        watched || uses_slot && self.slot_waits(player) || waits_for_click
    }

    pub(super) fn forget_clicks(&mut self, player: EntityId) {
        self.slots.remove(&player);
        self.clicks.retain(|(p, _), _| *p != player);
    }
}

impl State {
    /// Notes a switch of the held slot that waits for plugins. False if none watches.
    ///
    /// `ponytail:` digs and uses wait behind the switch, a drop of the same tick takes the
    /// old slot. Upgrade path: name the drops in `must_wait` and hold them as actions.
    pub(crate) fn ask_slot(&mut self, player: EntityId) -> bool {
        if !self.watched("orewyn:player/held-slot") {
            return false;
        }
        self.actions.slots.entry(player).or_default().waiting += 1;
        true
    }

    /// A switch was answered. After the last one a client that was refused is put back on
    /// the slot that the kernel holds.
    pub(super) fn slot_answered(&mut self, player: EntityId, refused: bool) {
        let Some(wait) = self.actions.slots.get_mut(&player) else {
            return;
        };
        wait.waiting = wait.waiting.saturating_sub(1);
        wait.refused |= refused;
        if wait.waiting > 0 {
            return;
        }
        let refused = wait.refused;
        self.actions.slots.remove(&player);
        if refused {
            let selected = self.inventory(player).selected;
            self.send_command(player, PlayerCommand::HeldSlot(selected));
        }
    }

    /// What a swing, a dig or a use shows of the world. `switched` is the slot that the
    /// player switches to before it, if a switch waits.
    pub(super) fn click_facts(&mut self, q: &Queued, switched: Option<u8>) -> Option<ClickFacts> {
        let (hand, block) = match &q.action {
            ClientAction::Swing => (Hand::Main, None),
            ClientAction::Dig(d) => (Hand::Main, Some(d.block)),
            ClientAction::UseOnBlock(u) => (u.hand, Some(u.block)),
            ClientAction::UseItem(u) => (u.hand, None),
            _ => return None,
        };
        let queued = self.peek_queued_slot(q.seq).or(switched);
        let inventory = self.inventory(q.player);
        let slot = queued.unwrap_or(inventory.selected);
        let item = inventory.in_hand(hand, slot).map(|s| s.kind.name.clone());
        let point = match &q.action {
            ClientAction::Dig(d) => self.looked_at(q.player, d),
            _ => None,
        };
        let after_click = matches!(&q.action, ClientAction::UseItem(u)
            if self.actions.after_click(q.player, u.hand, self.tick));
        Some(ClickFacts {
            item,
            block: block.and_then(|at| self.block_name_at(q.player, at)),
            point,
            after_click,
        })
    }

    /// Where the player's look meets the face that it digs; a dig has no point of its own.
    fn looked_at(&self, player: EntityId, dig: &Dig) -> Option<[f64; 3]> {
        let at = self.activity.positions.get(&player)?;
        let sneaking = self.bodies.get(&player).is_some_and(|b| b.stance.sneaking);
        let eyes = [at.x, at.y + if sneaking { 1.27 } else { 1.62 }, at.z];
        let (yaw, pitch) = (
            f64::from(at.yaw).to_radians(),
            f64::from(at.pitch).to_radians(),
        );
        let look = [
            -libm::sin(yaw) * libm::cos(pitch),
            -libm::sin(pitch),
            libm::cos(yaw) * libm::cos(pitch),
        ];
        let low = dig.block.map(f64::from);
        let (axis, side) = match dig.face {
            Face::West => (0, 0.0),
            Face::East => (0, 1.0),
            Face::Down => (1, 0.0),
            Face::Up => (1, 1.0),
            Face::North => (2, 0.0),
            Face::South => (2, 1.0),
        };
        let toward = *look.get(axis)?;
        let distance = (low.get(axis)? + side - eyes.get(axis)?) / toward;
        if !distance.is_finite() || distance < 0.0 {
            return None;
        }
        Some(std::array::from_fn(|i| {
            (eyes[i] + look[i] * distance).clamp(low[i], low[i] + 1.0)
        }))
    }
}
