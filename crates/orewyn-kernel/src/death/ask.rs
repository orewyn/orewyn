//! What plugins decide about deaths and respawns: `orewyn:player/death` and `respawn`
//! ([ADR-0436](../../../../docs/adr/ADR-0436-plugins-decide-death-and-respawn.md)). What no
//! plugin watches happens at once; what one watches waits for the next tick.

use orewyn_shared::world::game_rules::KEEP_INVENTORY;

use crate::model::{CombatCommand, PlayerCommand};

use crate::kernel::combat::Source;
use crate::kernel::events::chain::{Applied, New};
use crate::kernel::events::resolve::Resolution;
use crate::kernel::events::wire::{Body, Datum, LifeCall};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

use super::{Saving, Slayer};

pub(crate) const DEATH: &str = "orewyn:player/death";
const RESPAWN: &str = "orewyn:player/respawn";

/// A death that waits for the plugins.
#[derive(Debug, Clone)]
pub(super) struct Dying {
    last: Source,
    killer: Option<Slayer>,
    raised: bool,
}

/// Where a respawn that a client asked for stands.
#[derive(Debug, Clone)]
pub(super) enum Returning {
    /// To be raised.
    Asked,
    /// The plugins decide.
    Raised,
    /// Allowed, to the world that they set, if they set one. It may wait for a chunk.
    Allowed(Option<String>),
}

impl super::Deaths {
    pub(super) fn chosen_world(&self, player: EntityId) -> Option<String> {
        match self.returning.get(&player) {
            Some(Returning::Allowed(world)) => world.clone(),
            _ => None,
        }
    }
}

impl super::Deaths {
    /// Whether a death or a respawn waits to be raised.
    pub(crate) fn waits_for_plugins(&self) -> bool {
        self.dying.values().any(|d| !d.raised)
            || self
                .returning
                .values()
                .any(|r| matches!(r, Returning::Asked))
    }
}

impl State {
    /// A player has no health left.
    pub(crate) fn die(&mut self, player: EntityId, last: Source, killer: Option<Slayer>) {
        if !self.members.contains_key(&player) || self.deaths.is_dead(player) {
            return;
        }
        if self.watched(DEATH) {
            let dying = Dying {
                last,
                killer,
                raised: false,
            };
            self.deaths.dying.insert(player, dying);
        } else {
            self.kill(player, last, killer.as_ref(), None);
        }
    }

    /// Respawns a player who joins dead: it left from its death screen. It stays dead
    /// while the plugins decide or the chunk of its bed or anchor loads, and nobody sees it
    /// fall again.
    pub(crate) fn respawn_joined(&mut self, player: EntityId) {
        let died = self.tick.saturating_sub(super::FALLING_TICKS);
        self.deaths.dead.insert(player, died);
        self.respawn(player);
    }

    /// The client of a dead player asked to come back.
    pub(crate) fn respawn(&mut self, player: EntityId) {
        if !self.deaths.dead.contains_key(&player) {
            return;
        }
        match self.deaths.returning.get(&player) {
            Some(Returning::Allowed(_)) => self.revive(player),
            Some(_) => {}
            None if self.watched(RESPAWN) => {
                self.deaths.returning.insert(player, Returning::Asked);
            }
            None => self.revive(player),
        }
    }

    /// A player who leaves before its death is decided dies, so that leaving saves nothing.
    pub(crate) fn settle_death(&mut self, player: EntityId) {
        if let Some(dying) = self.deaths.dying.remove(&player) {
            self.kill(player, dying.last, dying.killer.as_ref(), None);
        }
    }

    /// The events of the deaths and respawn requests of the last tick.
    pub(crate) fn life_events(&mut self) -> Vec<New> {
        let mut calls = Vec::new();
        let data = self.player_settings.combat.clone();
        for (&player, dying) in self.deaths.dying.iter_mut().filter(|(_, d)| !d.raised) {
            dying.raised = true;
            let kind = data.as_ref().and_then(|d| d.damage_type(dying.last.kind));
            let kind = kind.map(|t| format!("minecraft:{}", t.name));
            let killer = dying.killer.as_ref().map(|k| k.id);
            let last = dying.last.kind;
            calls.push((DEATH, player, killer, kind.unwrap_or_default(), Some(last)));
        }
        let asked = |r: &Returning| matches!(r, Returning::Asked);
        let waiting: Vec<EntityId> = self
            .deaths
            .returning
            .iter()
            .filter(|(_, r)| asked(r))
            .map(|(&p, _)| p)
            .collect();
        for player in waiting {
            self.deaths.returning.insert(player, Returning::Raised);
            calls.push((RESPAWN, player, None, self.expected_world(player), None));
        }
        calls
            .into_iter()
            .filter_map(|(event, player, killer, text, last)| {
                let world = self.members.get(&player)?.clone();
                let doomed = last.map(|kind| self.doomed(player, kind));
                let player = self.handles.ensure(player);
                let call = if let Some(doomed) = doomed {
                    let keep_inventory = self.rules_of(&world).bool(KEEP_INVENTORY);
                    LifeCall::Death {
                        keep_inventory,
                        player,
                        // The event names players only.
                        killer: killer
                            .filter(|k| self.members.contains_key(k))
                            .map(|k| self.handles.ensure(k)),
                        kind: text,
                        doomed,
                    }
                } else {
                    LifeCall::Respawn { player, to: text }
                };
                Some(New {
                    event: event.into(),
                    world: self.world_names.share(&world),
                    body: Body::Life(call),
                    reply: None,
                })
            })
            .collect()
    }

    /// The world that a dead player comes back in if no plugin says otherwise. A bed or an
    /// anchor that is gone shows only at the respawn itself.
    fn expected_world(&self, player: EntityId) -> String {
        let point = self.rest.respawn_point(player).map(|p| &p.dimension);
        if let Some(world) = point.filter(|world| self.chunks.contains_key(*world)) {
            return world.clone();
        }
        let from = self.members.get(&player).map_or("", String::as_str);
        from.to_owned()
    }

    /// Does what nothing cancelled.
    pub(crate) fn apply_life(&mut self, call: &LifeCall, res: &Resolution) -> Applied {
        let Some(player) = self.handles.resolve(call.player()) else {
            return Applied::Refused("the player left".to_owned());
        };
        let field = |name: &str| {
            let field = res.fields.iter().find(|f| f.field == name);
            field.and_then(|f| f.values.first())
        };
        match call {
            LifeCall::Death { .. } => {
                let keep = match field("keep-inventory") {
                    Some(Datum::Int(keep)) => Some(*keep != 0),
                    _ => None,
                };
                if let Some(dying) = self.deaths.dying.remove(&player) {
                    self.kill(player, dying.last, dying.killer.as_ref(), keep);
                    self.send_vitals(player);
                }
            }
            LifeCall::Respawn { to: expected, .. } => {
                let chosen = match field("to") {
                    Some(Datum::Str(to)) if to != expected => Some(to.clone()),
                    _ => None,
                };
                if chosen
                    .as_ref()
                    .is_some_and(|w| !self.chunks.contains_key(w))
                {
                    return Applied::Failed("world".to_owned());
                }
                if let Some(returning) = self.deaths.returning.get_mut(&player) {
                    *returning = Returning::Allowed(chosen);
                    self.revive(player);
                }
            }
        }
        Applied::Ok(Vec::new())
    }

    /// A cancelled death leaves the player alive, with full health unless a plugin set
    /// one. A cancelled respawn leaves it dead, with a new death screen, whose button
    /// works again.
    pub(crate) fn cancel_life(&mut self, call: &LifeCall, res: &Resolution) {
        let Some(player) = self.handles.resolve(call.player()) else {
            return;
        };
        match call {
            LifeCall::Death { .. } => {
                if self.deaths.dying.remove(&player).is_some() {
                    let saving = Saving::of(res);
                    let living = self.living(player);
                    let most = living.max_health();
                    living.health = saving.health.map_or(most, |h| h.min(most));
                    self.send_vitals(player);
                    if let Some(item) = saving.totem {
                        self.show_totem(player, &item);
                    }
                }
            }
            LifeCall::Respawn { .. } => {
                if self.deaths.returning.remove(&player).is_some() {
                    let died = CombatCommand::Died {
                        message: None,
                        immediate: false,
                    };
                    self.send_command(player, PlayerCommand::Combat(died));
                }
            }
        }
    }
}
