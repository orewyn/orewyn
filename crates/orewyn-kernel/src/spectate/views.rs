//! How a view through an entity begins, follows its target and ends.

use uuid::Uuid;

use crate::kernel::events::wire::Change;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::ClientOp;
use crate::model::{GameMode, PlayerCommand, SpectateEndReason, Tracked};

use super::{Camera, Spot};

impl State {
    /// Where the target is, unless it is hidden from the spectator.
    pub(super) fn spot_for(&self, player: EntityId, target: Uuid) -> Option<Spot> {
        let seen = |s: &Spot| self.sees_entity(player, s.tracked);
        self.spot(target).filter(seen)
    }

    /// Puts a spectator at the target, in its world, and gives it the target's view.
    pub(crate) fn view_through(&mut self, player: EntityId, target: Uuid) {
        let found = self.players.iter().find(|(_, e)| **e == player);
        let Some(&uuid) = found.map(|(uuid, _)| uuid) else {
            return;
        };
        if uuid == target {
            return self.end_view(player, SpectateEndReason::Stopped);
        }
        let Some(spot) = self.spot_for(player, target) else {
            return;
        };
        let look = self.activity.positions.get(&player);
        let look = look.map_or(spot.rotation, |p| [p.yaw, p.pitch]);
        // Taken first, so that the teleport does not end it as one of its own.
        let old = self.release_camera(player);
        self.move_spectator(player, &spot.world, spot.position, look);
        let camera = Camera {
            player: uuid,
            target,
            shown: None,
        };
        self.cameras.insert(player, camera);
        if old != Some(target) {
            if let Some(old) = old {
                self.report(
                    player,
                    Change::SpectateEnd(old, SpectateEndReason::Switched),
                );
            }
            self.report(player, Change::SpectateStart(target));
        }
    }

    /// Puts a spectator where the target is. As vanilla, it stays a spectator, whatever
    /// the game mode of the target's world.
    pub(crate) fn move_spectator(
        &mut self,
        player: EntityId,
        world: &str,
        position: [f64; 3],
        look: [f32; 2],
    ) {
        self.move_to(player, world, position, look);
        self.forget_world_mode(player);
        if self.game_mode(player) != GameMode::Spectator {
            self.apply_client(player, ClientOp::GameMode(GameMode::Spectator));
        }
    }

    /// Gives a client its own view back, and tells the plugins why.
    pub(crate) fn stop_camera(&mut self, player: EntityId, why: SpectateEndReason) {
        if let Some(target) = self.release_camera(player) {
            self.report(player, Change::SpectateEnd(target, why));
        }
    }

    /// Takes the camera away and tells the client. Returns what it viewed through.
    fn release_camera(&mut self, player: EntityId) -> Option<Uuid> {
        let camera = self.cameras.remove(&player)?;
        let back = Tracked::Camera {
            player: camera.player,
            target: None,
        };
        self.send_command(player, PlayerCommand::Others(vec![back]));
        Some(camera.target)
    }

    /// Gives a client its own view back, and puts it where the camera was.
    pub(crate) fn end_view(&mut self, player: EntityId, why: SpectateEndReason) {
        self.stop_camera(player, why);
        self.set_back(player);
    }

    /// What a plugin asks for: a spectator views through `target`, or through itself again.
    pub(crate) fn set_camera(&mut self, player: EntityId, target: Option<Uuid>) {
        if self.game_mode(player) != GameMode::Spectator {
            return;
        }
        match target.filter(|&t| self.uuid_of(player) != Some(t)) {
            Some(target) => self.view_through(player, target),
            None if self.cameras.contains_key(&player) => {
                self.end_view(player, SpectateEndReason::Stopped);
            }
            None => {}
        }
    }

    /// Moves each spectator with its target. Sneaking, leaving spectator mode and a
    /// target that is gone or in another world end the view.
    pub(crate) fn follow_cameras(&mut self) {
        let cameras: Vec<(EntityId, Uuid)> = self
            .cameras
            .iter()
            .map(|(&player, c)| (player, c.target))
            .collect();
        for (player, target) in cameras {
            let sneaks = self.body(player).stance.sneaking;
            let spot = self
                .spot_for(player, target)
                .filter(|s| self.members.get(&player) == Some(&s.world));
            let spectates = self.game_mode(player) == GameMode::Spectator;
            let (Some(spot), false, true) = (spot, sneaks, spectates) else {
                let why = match (spectates, sneaks) {
                    (false, _) => SpectateEndReason::GameMode,
                    (true, true) => SpectateEndReason::Sneak,
                    (true, false) => SpectateEndReason::TargetLeft,
                };
                self.end_view(player, why);
                continue;
            };
            if let Some(old) = self.activity.positions.get(&player).copied() {
                self.set_position(player, old.moved(Some(spot.position), Some(spot.rotation)));
            }
        }
    }
}
