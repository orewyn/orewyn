//! What plugins decide about deaths and respawns: `orewyn:player/death` and `respawn`
//! ([ADR i0960](../../../../../docs/adr/i0960-plugins-decide-death-and-respawn.md)). What no
//! plugin watches happens at once; what one watches waits for the next tick.

use orewyn_shared::world::game_rules::KEEP_INVENTORY;

use crate::model::{CombatCommand, PlayerCommand};

use crate::kernel::combat::DamageKind;
use crate::kernel::events::chain::{Applied, New};
use crate::kernel::events::resolve::Resolution;
use crate::kernel::events::wire::{Body, Datum, LifeCall};
use crate::kernel::partition::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

pub(crate) const DEATH: &str = "orewyn:player/death";
const RESPAWN: &str = "orewyn:player/respawn";

/// A death that waits for the plugins.
#[derive(Debug, Clone, Copy)]
pub(super) struct Dying {
    kind: DamageKind,
    killer: Option<EntityId>,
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

impl State {
    /// A player has no health left.
    pub(crate) fn die(&mut self, player: EntityId, kind: DamageKind, killer: Option<EntityId>) {
        if !self.members.contains_key(&player) || self.deaths.is_dead(player) {
            return;
        }
        if self.watched(DEATH) {
            let dying = Dying {
                kind,
                killer,
                raised: false,
            };
            self.deaths.dying.insert(player, dying);
        } else {
            self.kill(player, kind, killer, None);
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
            self.kill(player, dying.kind, dying.killer, None);
        }
    }

    /// The events of the deaths and respawn requests of the last tick.
    pub(crate) fn life_events(&mut self) -> Vec<New> {
        let mut calls = Vec::new();
        let data = self.player_settings.combat.clone();
        for (&player, dying) in self.deaths.dying.iter_mut().filter(|(_, d)| !d.raised) {
            dying.raised = true;
            let kind = data.as_ref().and_then(|d| d.damage_type(dying.kind));
            let kind = kind.map(|t| format!("minecraft:{}", t.name));
            calls.push((DEATH, player, dying.killer, kind.unwrap_or_default()));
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
            calls.push((RESPAWN, player, None, self.expected_world(player)));
        }
        calls
            .into_iter()
            .filter_map(|(event, player, killer, text)| {
                let world = self.members.get(&player)?.clone();
                let at = self.parts.positions.get(&player).map(Position::block);
                let region = at.and_then(|[x, _, z]| {
                    #[expect(clippy::cast_possible_truncation, reason = "a block position")]
                    let (x, z) = (x.floor() as i32, z.floor() as i32);
                    self.parts.region_at(&world, x, z)
                });
                let player = self.handles.ensure(player);
                let call = if event == DEATH {
                    let keep_inventory = self.rules_of(&world).bool(KEEP_INVENTORY);
                    LifeCall::Death {
                        keep_inventory,
                        player,
                        killer: killer.map(|k| self.handles.ensure(k)),
                        kind: text,
                    }
                } else {
                    LifeCall::Respawn { player, to: text }
                };
                Some(New {
                    event: event.to_owned(),
                    world,
                    region,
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
        self.respawn_world(from)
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
                    self.kill(player, dying.kind, dying.killer, keep);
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

    /// A cancelled death leaves the player alive with full health. A cancelled respawn
    /// leaves it dead, with a new death screen, whose button works again.
    pub(crate) fn cancel_life(&mut self, call: &LifeCall) {
        let Some(player) = self.handles.resolve(call.player()) else {
            return;
        };
        match call {
            LifeCall::Death { .. } => {
                if self.deaths.dying.remove(&player).is_some() {
                    let living = self.living(player);
                    living.health = living.max_health();
                    self.send_vitals(player);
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
