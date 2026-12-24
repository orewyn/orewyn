//! `teleport` and `gamemode`.

use crate::model::GameMode;
use crate::model::command::{ArgKind, Invocation};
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
            let Some(position) = self.vec3(by, i.arg("location"), false) else {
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

    /// Puts one entity, a player or not, where a teleport goes.
    fn teleport_one(&mut self, entity: EntityId, to: &To) {
        let Some((world, _, rotation)) = self.place_of(entity) else {
            return;
        };
        let world = to.world.clone().unwrap_or(world);
        let look = to.look.unwrap_or(rotation);
        // As in vanilla it gets off what it rides; riders follow only within a world.
        if self.entities.all.contains_key(&entity) {
            self.entities.part(entity, &world);
        }
        if let Some(e) = self.entities.all.get_mut(&entity) {
            (e.world, e.position, e.rotation) = (world, to.position, look);
            e.velocity = [0.0; 3];
        } else {
            let to = Teleport {
                world,
                position: to.position,
                rotation: look,
                cause: TeleportCause::Command,
                moves: true,
            };
            self.ask_teleport(entity, to);
        }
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
    for &entity in &who {
        st.teleport_one(entity, &to);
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
    let who = match i.args.get("targets") {
        Some(word) => st.targets(by, word),
        None => match by.executor.filter(|e| st.players.values().any(|p| p == e)) {
            Some(p) => vec![p],
            None => return st.reply(by, "A player is required to run this command here"),
        },
    };
    for player in who {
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
        None => by.executor.filter(|e| st.players.values().any(|p| p == e)),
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
        let player = st.players.iter().find(|(_, e)| **e == found);
        let other = st.entities.all.get(&found).map(|e| e.uuid);
        player.map(|(uuid, _)| *uuid).or(other)
    };
    let own = st.players.iter().find(|(_, e)| **e == player);
    if target.is_some() && own.map(|(uuid, _)| *uuid) == target {
        return st.reply(by, "Cannot spectate yourself");
    }
    if st.game_mode(player) != GameMode::Spectator {
        let name = st.player_name(player);
        return st.reply(by, &format!("{name} is not in spectator mode"));
    }
    let Some(target) = target else {
        st.stop_camera(player);
        st.set_back(player);
        return st.answer(by, "No longer spectating");
    };
    if st.spot(target).is_none() {
        return st.reply(by, &format!("{word} cannot be spectated"));
    }
    st.view_through(player, target);
    st.answer(by, &format!("Now spectating {word}"));
}
