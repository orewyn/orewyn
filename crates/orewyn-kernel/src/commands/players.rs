//! `teleport` and `gamemode`.

use crate::kernel::blocks::sweeps::{Mover, forget};
use crate::model::command::{ArgKind, Invocation};
use crate::model::{GameMode, SpectateEndReason};
use uuid::Uuid;

use super::Source;
use crate::kernel::events::wire::{ModeCause, Teleport, TeleportCause};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::ClientOp;

impl State {
    /// Puts a player at a position of a world, which may be the one it is in.
    pub(crate) fn move_to(
        &mut self,
        player: EntityId,
        world: &str,
        position: [f64; 3],
        look: [f32; 2],
    ) {
        self.move_player(player, world);
        self.apply_client(
            player,
            ClientOp::Teleport {
                position,
                rotation: look,
            },
        );
    }
}

/// The furthest from the origin that vanilla teleports to.
const WORLD_LIMIT: f64 = 30_000_000.0;

/// Where a teleport goes.
struct To {
    /// The world; `None` keeps each entity's own.
    world: Option<String>,
    position: [f64; 3],
    /// `None` keeps each entity's own.
    look: Option<[f32; 2]>,
    /// The words of the answer.
    label: String,
}

impl State {
    fn teleport_to(&mut self, by: &Source, i: &Invocation) -> Option<To> {
        let destination = i.arg("destination");
        if destination.is_empty() {
            let Some(position) = self.vec3(by, i.arg("location"), true) else {
                self.reply(by, "Not a position");
                return None;
            };
            if position
                .iter()
                .any(|v| !v.is_finite() || v.abs() > WORLD_LIMIT)
            {
                self.reply(by, "Invalid position for teleport");
                return None;
            }
            let typed = i.args.get("rotation");
            let look = typed.and_then(|r| Self::rotation(by, r));
            let [x, y, z] = position;
            let label = format!("{x:.6}, {y:.6}, {z:.6}");
            let world = Some(by.world.clone());
            return Some(To {
                world,
                position,
                look,
                label,
            });
        }
        let target = *self.some_of(by, &ArgKind::Entity, destination).first()?;
        let (world, position, rotation) = self.place_of(target)?;
        Some(To {
            world: Some(world),
            position,
            look: Some(rotation),
            label: self.entity_name(target),
        })
    }

    /// Puts one entity, a player or not, where a teleport goes. Returns whether it goes.
    fn teleport_one(&mut self, entity: EntityId, to: &To) -> bool {
        let Some((world, _, rotation)) = self.place_of(entity) else {
            return false;
        };
        if self.chunked(entity).is_some() {
            // It does not cross worlds, which would make it another entity.
            let here = to.world.as_ref().is_none_or(|w| *w == world);
            let look = to.look.unwrap_or(rotation);
            return here && self.move_chunked(entity, to.position, Some(look));
        }
        let world = to.world.clone().unwrap_or(world);
        let look = to.look.unwrap_or(rotation);
        if self.entities.all.contains_key(&entity) {
            self.entities.move_to(entity, &world);
        }
        if let Some(e) = self.entities.all.get_mut(&entity) {
            (e.position, e.rotation) = (to.position, look);
            e.velocity = [0.0; 3];
            forget(self.chunks.values_mut(), Mover::Entity(entity));
        } else {
            let to = Teleport {
                world,
                position: to.position,
                rotation: look,
                cause: TeleportCause::Command,
                moves: true,
                seamless: false,
            };
            self.ask_teleport(entity, to);
        }
        true
    }
}

pub(super) fn teleport(st: &mut State, by: &Source, i: &Invocation) {
    let who = match i.args.get("targets") {
        Some(word) => st.some_of(by, &ArgKind::Entities, word),
        None => match by.executor {
            Some(e) => vec![e],
            None => return st.reply(by, "Name the players to move"),
        },
    };
    if who.is_empty() {
        return;
    }
    let Some(to) = st.teleport_to(by, i) else {
        return;
    };
    let mut who = who;
    who.retain(|&entity| st.teleport_one(entity, &to));
    if who.is_empty() {
        return st.reply(by, "No entity was teleported");
    }
    let subject = match who.as_slice() {
        [one] => st.entity_name(*one),
        many => format!("{} entities", many.len()),
    };
    st.success(by, &format!("Teleported {subject} to {}", to.label));
}

pub(super) fn gamemode(st: &mut State, by: &Source, i: &Invocation) {
    let Some(mode) = GameMode::parse(i.arg("mode")) else {
        return;
    };
    for player in st.targets_or_self(by, i) {
        st.ask_game_mode(player, mode, ModeCause::Command);
        let name = st.player_name(player);
        st.success(by, &format!("Set {name}'s game mode to {}", mode.name()));
    }
}

/// `spectate [<target> [<player>]]`, with vanilla's words. The target is a player or the
/// UUID of an entity; without one the view goes back.
pub(super) fn spectate(st: &mut State, by: &Source, i: &Invocation) {
    let player = match i.args.get("player") {
        Some(word) => st.targets(by, word).first().copied(),
        None => st.player_executor(by),
    };
    let Some(player) = player else {
        return st.reply(by, "Name the player");
    };
    let word = i.arg("target");
    let target = if word.is_empty() {
        None
    } else if let Ok(uuid) = Uuid::parse_str(word) {
        Some(uuid)
    } else {
        let Some(&found) = st.some_of(by, &ArgKind::Entity, word).first() else {
            return;
        };
        let other = st.entities.all.get(&found).map(|e| e.uuid);
        let other = other.or_else(|| st.chunked(found).map(|c| c.uuid));
        st.uuid_of(found).or(other)
    };
    if target.is_some() && st.uuid_of(player) == target {
        return st.reply(by, "Cannot spectate yourself");
    }
    if st.game_mode(player) != GameMode::Spectator {
        let name = st.player_name(player);
        return st.reply(by, &format!("{name} is not in spectator mode"));
    }
    let Some(target) = target else {
        st.end_view(player, SpectateEndReason::Stopped);
        return st.answer(by, "No longer spectating");
    };
    if st.spot(target).is_none() {
        return st.reply(by, &format!("{word} cannot be spectated"));
    }
    st.view_through(player, target);
    st.answer(by, &format!("Now spectating {word}"));
}
