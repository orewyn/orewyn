//! What a plugin does with sleep and respawn points through `host:players/change`
//! ([ADR-0589](../../../../../docs/adr/ADR-0589-plugins-run-sleep-and-respawn-points.md)).
//! What a plugin does itself raises no event, so no plugin asks itself.

use orewyn_shared::world::behaviour::Pos;

use super::bed::lying;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::ClientOp;
use crate::model::{GameMode, RespawnPoint};

/// A change of a player's sleep or respawn point, as a plugin asked for it.
#[derive(Debug, Clone, PartialEq)]
pub enum RestChange {
    /// Lie down in the bed with a half at this block of the player's world.
    Sleep(Pos),
    /// Get up.
    Wake,
    /// The new respawn point; `None` for the spawn point of the world.
    Point(Option<RespawnPoint>),
}

impl State {
    pub(crate) fn change_rest(&mut self, player: EntityId, change: RestChange) {
        match change {
            RestChange::Sleep(bed) => self.lay_down(player, bed),
            RestChange::Wake => self.leave_bed(player),
            RestChange::Point(point) => self.rest.restore_point(player, point),
        }
    }

    /// Puts a living player into a free bed, wherever in its world it stands.
    fn lay_down(&mut self, player: EntityId, pos: Pos) {
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        let unable = self.rest.is_asleep(player)
            || self.deaths.is_dead(player)
            || self.game_mode(player) == GameMode::Spectator;
        if unable || !self.is_bed(&world, pos) {
            return;
        }
        let Some((head, _)) = self.bed_head(&world, pos) else {
            return;
        };
        if self.rest.is_taken(&world, head) {
            return;
        }
        // Takes the player off its vehicle and tells its client where it lies.
        let at = self.activity.positions.get(&player);
        let rotation = at.map_or([0.0, 0.0], |p| [p.yaw, p.pitch]);
        let position = lying(head);
        self.apply_client(player, ClientOp::Teleport { position, rotation });
        self.sleep(player, &world, head);
    }
}
