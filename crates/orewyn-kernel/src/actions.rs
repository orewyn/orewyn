//! Client actions: what the edge queued since the last tick becomes events,
//! and a cancelled move becomes a setback
//! ([ADR-0103](../../../docs/adr/ADR-0103-client-events.md)).

use std::collections::BTreeMap;
use std::time::Instant;

use crate::kernel::statistics::movement::Step;
use crate::model::{Acted, ClientAction, Hand, Movement};

use crate::kernel::events::wire::Change;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

mod clicks;
mod figures;
mod gate;
mod outcome;
mod queue;
mod split;
mod unwatched;

/// An action that waits for its event.
#[derive(Debug)]
pub(crate) struct Queued {
    player: EntityId,
    seq: u64,
    arrival: Option<u32>,
    action: ClientAction,
}

/// What the kernel keeps about the actions of clients.
#[derive(Debug, Default)]
pub(crate) struct Actions {
    /// The completions that plugins are asked for.
    pub(crate) completions: crate::kernel::commands::Completions,
    /// The chat lines that wait for a plugin.
    pub(crate) held_chat: crate::kernel::chat::Held,
    /// Actions that raise their events in this tick.
    pub(crate) pending: Vec<Queued>,
    /// The arrival of the client action that is handled now; an event that it
    /// raises carries it.
    pub(crate) arrival: Option<u32>,
    /// The signed message of the line that runs now.
    pub(crate) saying: Option<Box<crate::model::ChatMessage>>,
    /// When the actions of the running tick began to count: arrivals count from here.
    pub(crate) drained: Option<Instant>,
    /// When the kernel stopped taking actions for the tick before the next one.
    pub(crate) opens: Option<Instant>,
    /// Whether the connection figures were taken in the last tick.
    metering: bool,
    /// The sequence number of the last action.
    seq: u64,
    /// Teleports ordered for each player.
    ordered: BTreeMap<EntityId, u32>,
    /// The held slot switches that wait for plugins.
    slots: BTreeMap<EntityId, clicks::SlotWait>,
    /// The last click of each hand on a block or an entity.
    clicks: BTreeMap<(EntityId, Hand), clicks::Click>,
    /// Players whose moves do not count until the client confirms a teleport.
    pub(crate) held: BTreeMap<EntityId, u32>,
    /// Drivers whose vehicle moves do not count until the client is at this place, where a
    /// cancel put the vehicle back.
    pub(crate) ride_held: BTreeMap<EntityId, [f64; 3]>,
}

impl Actions {
    /// A teleport goes to the client: its moves do not count until it
    /// confirms. `ponytail:` a teleport dropped by a full command queue holds
    /// the player until the next one; upgrade path: resend it.
    pub(crate) fn teleported(&mut self, player: EntityId) {
        let n = self.ordered.entry(player).or_default();
        *n += 1;
        self.held.insert(player, *n);
    }

    pub(crate) fn confirmed(&mut self, player: EntityId, n: u32) {
        if self.held.get(&player) == Some(&n) {
            self.held.remove(&player);
        }
    }

    /// Whether a use of an item by the player still waits for its event.
    pub(crate) fn awaits_use(&self, player: EntityId) -> bool {
        let mut waiting = self.pending.iter();
        waiting.any(|q| q.player == player && matches!(q.action, ClientAction::UseItem(_)))
    }

    /// Whether a click of the player on a block still waits for its event.
    pub(crate) fn awaits_block_use(&self, player: EntityId) -> bool {
        let mut waiting = self.pending.iter();
        waiting.any(|q| q.player == player && matches!(q.action, ClientAction::UseOnBlock(_)))
    }

    pub(crate) fn forget(&mut self, player: EntityId) {
        self.ordered.remove(&player);
        self.held.remove(&player);
        self.forget_clicks(player);
    }
}

fn merged(before: Movement, after: Movement) -> Movement {
    Movement {
        position: after.position.or(before.position),
        rotation: after.rotation.or(before.rotation),
        ..after
    }
}

impl State {
    /// Whether a plugin subscribes to an event. An action that nobody
    /// watches costs no event.
    pub(crate) fn watched(&self, event: &str) -> bool {
        self.routes.heard(&self.catalog, event)
    }

    /// Whether a plugin subscribes to an event when it is about `item` used on `block`.
    pub(crate) fn watched_for(&self, event: &str, item: &str, block: &str) -> bool {
        let number = self.catalog.number(event);
        let subscribers = number.map_or(&[][..], |n| self.routes.subscribers(n));
        let mut slots = subscribers.iter().filter_map(|&i| self.slots.get(i));
        slots.any(|slot| slot.hears_use(event, item, block))
    }

    /// Takes actions in. Moves that nobody watches apply at once, the last position of a
    /// player among them wins, and what a packet leaves out stays. Watched actions raise
    /// events.
    pub(crate) fn apply_acts(&mut self, acts: Vec<Acted>) {
        let mut last: BTreeMap<EntityId, Movement> = BTreeMap::new();
        let mut watched: BTreeMap<&str, bool> = BTreeMap::new();
        let mut figures = figures::Figures::new();
        for mut a in acts {
            let Some(player) = self.players.get(&a.uuid).copied() else {
                continue;
            };
            self.taken(&a);
            if let ClientAction::Confirmed(n) = a.action {
                self.actions.confirmed(player, n);
                continue;
            }
            if let ClientAction::Suggest { id, line } = &a.action {
                self.suggest(player, *id, line);
                continue;
            }
            if let ClientAction::Connection(sample) = a.action {
                figures.entry(player).or_default().add(&sample);
                continue;
            }
            self.catch_up_before(&mut last, player, &a.action);
            a.action = self.sign_answer(player, a.action);
            let Some(action) = self.command_set(player, a.action) else {
                continue;
            };
            a.action = action;
            let tick = self.tick;
            self.actions.clicked(player, &a.action, tick);
            // The first of these that takes the action ends it.
            if self.gated(player, &a.action)
                || self.chat_waits(player, &a.action)
                || self.item_action(player, &a.action)
                || self.test_action(player, &a.action)
                || self.building_block_action(player, &a.action)
                || self.spectator_action(player, &a.action)
                || self.after_moves(player, &a.action)
            {
                continue;
            }
            let mut action = a.action;
            let (true, Some(event)) = (self.add_facts(player, &mut action), action.event()) else {
                continue;
            };
            let seen = *watched.entry(event).or_insert_with(|| self.watched(event));
            // An event names what is hit; what has no name is hit without one.
            let named = match action {
                ClientAction::Attack { target, .. } => self.hit_target(player, target).is_some(),
                _ => true,
            };
            if self.actions.queues(seen && named, player, &action, tick) {
                self.queue_watched(player, action);
            } else {
                self.apply_unwatched(player, action, &mut last);
            }
        }
        self.queue_figures(figures);
        self.all_taken(last);
    }

    /// Adds to an action what the kernel knows and plugins see. False ends the action.
    fn add_facts(&mut self, player: EntityId, action: &mut ClientAction) -> bool {
        self.locate_window(player, action);
        match action {
            ClientAction::VehicleMove(m) => self.driven(player, m),
            _ => true,
        }
    }

    pub(crate) fn is_flying(&self, player: EntityId) -> bool {
        let row = self.worlds.client_of(player);
        row.is_some_and(|c| c.abilities.flying)
    }

    /// Sets the position of a player after one of its moves.
    pub(crate) fn apply_movement(&mut self, player: EntityId, m: &Movement) {
        let body = self.body(player);
        let (stance, was_on_ground) = (body.stance, body.on_ground);
        body.on_ground = m.on_ground;
        // Landing ends a glide.
        let landed = m.on_ground && body.stance.gliding;
        body.stance.gliding &= !m.on_ground;
        if let Some(old) = self.activity.positions.get(&player).copied() {
            let new = old.moved(m.position, m.rotation);
            self.set_position(player, new);
            if m.position.is_some() {
                self.moves.went(player, new.block());
            }
            // As vanilla tells a jump: it left the ground upwards.
            let rose = was_on_ground && !m.on_ground && new.block()[1] > old.block()[1];
            if rose && !stance.gliding && !stance.swimming && !self.is_flying(player) {
                self.report(player, Change::Jump);
            }
            self.melee_moved(player, old.block(), new.block(), m.on_ground);
            self.fell(player, old.block(), new.block(), m.on_ground);
            self.sounded(
                player,
                (old.block(), new.block()),
                (was_on_ground, m.on_ground),
            );
            self.scratched(player, old.block(), new.block());
            self.projectiles
                .moved(player, self.tick, old.block(), new.block(), m.on_ground);
            self.tell_move(
                player,
                &Step {
                    from: old,
                    to: new,
                    stance,
                    was_on_ground,
                    on_ground: m.on_ground,
                },
            );
            if m.on_ground {
                self.step_on_block(player);
            }
        }
        if landed {
            self.resend_stance(player);
            self.report(player, Change::Glide(false));
        }
    }
}
