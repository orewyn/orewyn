//! A dead player comes back.

use crate::model::{GameMode, PlayerCommand, WorldInfo};

use crate::kernel::lifecycle::{ENTERED, LEFT};
use crate::kernel::rest::Spot;
use crate::kernel::spread::Found;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::ClientOp;

impl State {
    /// Brings a dead player back: in the world that the plugins chose, if they did, and
    /// else at its bed, anchor or world spawn point.
    pub(crate) fn revive(&mut self, player: EntityId) {
        if !self.deaths.dead.contains_key(&player) {
            return;
        }
        let Some(from) = self.members.get(&player).cloned() else {
            return;
        };
        // The chunk of its bed or anchor may have to load first.
        let spot = match self.deaths.chosen_world(player) {
            Some(world) => Spot::spawn_of(world),
            None => match self.respawn_spot(player, &from) {
                Some(spot) => spot,
                None => return,
            },
        };
        let to = spot.world;
        let Some(row) = self.worlds.row(&to) else {
            // The chosen world is gone: the player may ask again.
            self.deaths.returning.remove(&player);
            return;
        };
        // Without a bed or an anchor the player is spread around the spawn point, which may
        // wait for a chunk.
        let mut position = spot.position;
        if position.is_none() {
            match self.spread_spot(player, &to) {
                Found::Waiting => return,
                Found::AtSpawn => {}
                Found::At(at) => position = Some((at, row.rotation)),
            }
        }
        self.deaths.dead.remove(&player);
        self.deaths.returning.remove(&player);
        self.deaths.revived.insert(player);
        self.melee.forget(player);
        self.portals.forget(player);
        self.bodies.remove(&player);
        let moved = from != to;
        let handle = self.handles.ensure(player);
        if moved {
            self.raise(LEFT, handle, &from, &to);
            self.enter_world(player, &to);
        }
        // The new client and the new body start over; what plugins set stays.
        self.inventory(player).attributes.clear();
        self.keep_max_health(player);
        let living = self.living(player);
        living.health = living.max_health();
        self.place_at_spawn(player);
        if moved {
            self.raise(ENTERED, handle, &to, &from);
        }
        // The client starts without chunks.
        self.streams.remove(&player);
        let info = WorldInfo {
            id: to,
            spawn: row.spawn,
            rotation: row.rotation,
        };
        let revive = PlayerCommand::Revive {
            world: info,
            new_level: moved,
        };
        self.send_command(player, revive);
        // The client builds the level anew, with a clear sky.
        self.weather.shown.remove(&player);
        self.actions.teleported(player);
        if let Some((position, rotation)) = position {
            self.apply_client(player, ClientOp::Teleport { position, rotation });
        }
        if let Some(anchor) = spot.depleted {
            self.hear_depleted(player, anchor);
        }
        self.tell_body_again(player);
        if moved {
            self.enter_game_mode(player);
        }
        if self.is_hardcore(&from) {
            self.deaths.put_out(player);
            self.forget_world_mode(player);
            self.apply_client(player, ClientOp::GameMode(GameMode::Spectator));
        }
    }

    /// Tells the client of a revived player what it dropped with its old body.
    fn tell_body_again(&mut self, player: EntityId) {
        self.send_vitals(player);
        self.send_post_effects(player);
        self.show_difficulty(player);
        let experience = self.experience(player);
        self.send_command(player, PlayerCommand::Experience(experience));
        let selected = self.inventory(player).selected;
        self.send_command(player, PlayerCommand::HeldSlot(selected));
        self.show_window(player);
    }
}
