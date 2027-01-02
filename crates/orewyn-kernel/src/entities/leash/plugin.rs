//! A leash that a plugin ties, takes off or gives other lengths (`host:entities/any`). In the name of a player the
//! plugins are asked first, as for that player's own click.

use uuid::Uuid;

use super::{Leashing, Lengths, Tie};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// What a plugin asks of the leash of one mob or boat.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LeashAct {
    /// Tie it to the player, mob or boat `holder`, or take its leash off.
    Tie {
        /// Who holds it then.
        holder: Option<Uuid>,
        /// The player in whose name, whom the plugins are asked about.
        by: Option<Uuid>,
    },
    /// Give it these lengths for as long as `holder` holds it.
    Lengths {
        /// For whom.
        holder: Uuid,
        /// The length at which it breaks.
        snap: f64,
        /// The length from which it pulls; `None` never pulls.
        elastic: Option<f64>,
    },
}

impl State {
    pub(crate) fn leash_act(&mut self, leashed: Uuid, asked: LeashAct) {
        match asked {
            LeashAct::Tie { holder, by } => self.plugin_leash(leashed, holder, by),
            LeashAct::Lengths {
                holder,
                snap,
                elastic,
            } => self.give_lengths(leashed, holder, snap, elastic),
        }
    }

    fn give_lengths(&mut self, leashed: Uuid, holder: Uuid, snap: f64, elastic: Option<f64>) {
        let ends = self.leash_end(leashed).zip(self.leash_end(holder));
        if let Some((held, holder)) = ends.filter(|&(h, _)| self.leashable(h).is_some()) {
            let lengths = Lengths {
                holder,
                snap,
                elastic,
            };
            self.entities.leash_lengths.insert(held, lengths);
        }
    }

    /// Ties the mob or boat `leashed` to `holder`, or takes its leash off without one. No
    /// lead is spent or dropped. Does nothing when an end is missing or cannot be on a leash,
    /// or when the two are too far apart.
    fn plugin_leash(&mut self, leashed: Uuid, holder: Option<Uuid>, by: Option<Uuid>) {
        let Some(mob) = self.leash_end(leashed) else {
            return;
        };
        let Some(t) = self.tether(mob).filter(|_| self.leashable(mob).is_some()) else {
            return;
        };
        let (world, position, from) = (t.world.into_owned(), t.position, t.holder);
        let to = holder.map(|uuid| self.leash_end(uuid));
        let fits = match to {
            None => from.is_some(),
            Some(to) => to.is_some_and(|to| to != mob && self.leash_reaches(mob, to)),
        };
        if !fits {
            return;
        }
        let to = to.flatten();
        let sound = if to.is_some() { "tied" } else { "untied" };
        let Some(by) = by else {
            self.set_leash(mob, to);
            self.drop_empty_knot(from);
            self.lead_sound(&world, position, sound);
            return;
        };
        let Some(&player) = self.players.get(&by) else {
            return;
        };
        let tie = match to {
            None => None,
            Some(to) if to == player => Some(Tie::Player),
            // The event cannot name another player.
            Some(to) if self.members.contains_key(&to) => return,
            Some(to) => Some(Tie::Entity(to)),
        };
        let change = Leashing {
            mob,
            from,
            to: tie,
            lead: None,
            shears: None,
            drops: false,
            sound: Some(sound),
        };
        self.leash(player, &change);
    }

    /// The player, entity or boat with `uuid`.
    fn leash_end(&self, uuid: Uuid) -> Option<EntityId> {
        self.any_by_uuid(uuid).or_else(|| self.chunked_id(uuid))
    }
}
