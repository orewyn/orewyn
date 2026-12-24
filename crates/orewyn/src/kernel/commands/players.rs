//! Who a command acts on, `teleport` and `gamemode`.

use crate::model::GameMode;
use crate::model::command::Invocation;
use uuid::Uuid;

use super::Source;
use crate::kernel::partition::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::ClientOp;

impl State {
    /// The players that a name or a selector means; the sender is told when
    /// there is none.
    pub(super) fn targets(&mut self, by: Source, word: &str) -> Vec<EntityId> {
        let found: Vec<EntityId> = match word {
            "@a" => self.players.values().copied().collect(),
            // The nearest player of the sender is the sender.
            "@s" | "@p" => by.player.into_iter().collect(),
            name => self
                .players
                .values()
                .copied()
                .filter(|p| self.player_name(*p).eq_ignore_ascii_case(name))
                .collect(),
        };
        if found.is_empty() {
            self.reply(by, "No player was found");
        }
        found
    }

    /// The world of the sender; the default world for standard input.
    pub(super) fn world_of_source(&self, by: Source) -> String {
        by.player
            .and_then(|p| self.members.get(&p).cloned())
            .unwrap_or_else(|| self.worlds.default_world().to_owned())
    }
}

/// `x y z`, where `~` counts from `base`.
pub(super) fn coordinates(text: &str, base: [f64; 3]) -> Option<[f64; 3]> {
    let mut words = text.split(' ');
    let mut out = [0.0; 3];
    for (value, base) in out.iter_mut().zip(base) {
        let word = words.next()?;
        *value = match word.strip_prefix('~') {
            Some("") => base,
            Some(offset) => base + offset.parse::<f64>().ok()?,
            None => word.parse().ok()?,
        };
    }
    Some(out)
}

impl State {
    /// Where the sender is; the origin for standard input.
    pub(super) fn position_of(&self, by: Source) -> Position {
        by.player
            .and_then(|p| self.parts.positions.get(&p).copied())
            .unwrap_or(Position::at((0.0, 0.0, 0.0)))
    }
}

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

pub(super) fn teleport(st: &mut State, by: Source, i: &Invocation) {
    let who = match i.args.get("targets") {
        Some(word) => st.targets(by, word),
        None => match by.player {
            Some(p) => vec![p],
            None => return st.reply(by, "Name the players to move"),
        },
    };
    let destination = i.arg("destination");
    let (world, position, look, label) = if destination.is_empty() {
        let here = st.position_of(by);
        let Some(to) = coordinates(i.arg("location"), here.block()) else {
            return st.reply(by, "Not a position");
        };
        let label = format!("{} {} {}", to[0], to[1], to[2]);
        (None, to, None, label)
    } else {
        let Some(&target) = st.targets(by, destination).first() else {
            return;
        };
        let Some(p) = st.parts.positions.get(&target).copied() else {
            return;
        };
        let world = st.members.get(&target).cloned();
        let label = st.player_name(target);
        (world, p.block(), Some([p.yaw, p.pitch]), label)
    };
    for player in who {
        let old = st.parts.positions.get(&player).copied();
        let look = look.unwrap_or_else(|| old.map_or([0.0, 0.0], |p| [p.yaw, p.pitch]));
        let world = world
            .clone()
            .or_else(|| st.members.get(&player).cloned())
            .unwrap_or_default();
        st.move_to(player, &world, position, look);
        let name = st.player_name(player);
        st.success(by, &format!("Teleported {name} to {label}"));
    }
}

pub(super) fn gamemode(st: &mut State, by: Source, i: &Invocation) {
    let Some(mode) = GameMode::parse(i.arg("mode")) else {
        return;
    };
    let who = match i.args.get("targets") {
        Some(word) => st.targets(by, word),
        None => match by.player {
            Some(p) => vec![p],
            None => return st.reply(by, "Name the players"),
        },
    };
    for player in who {
        st.apply_client(player, ClientOp::GameMode(mode));
        let name = st.player_name(player);
        st.success(by, &format!("Set {name}'s game mode to {}", mode.name()));
    }
}

/// `spectate [<target> [<player>]]`, with vanilla's words. The target is a player or the
/// UUID of an entity; without one the view goes back.
pub(super) fn spectate(st: &mut State, by: Source, i: &Invocation) {
    let player = match i.args.get("player") {
        Some(word) => st.targets(by, word).first().copied(),
        None => by.player,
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
        let Some(&found) = st.targets(by, word).first() else {
            return;
        };
        let uuid = st.players.iter().find(|(_, e)| **e == found);
        uuid.map(|(uuid, _)| *uuid)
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
