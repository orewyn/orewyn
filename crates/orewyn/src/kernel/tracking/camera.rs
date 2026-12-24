//! Tells a spectator's client to view through its target, once it shows it.

use crate::kernel::tick::State;
use crate::model::Tracked;

use super::deliver::Outbox;

impl State {
    /// A client ignores a camera on an entity that it does not have, so the camera waits
    /// for the spawn, and is sent again after the target left view or became a new
    /// entity, as an NPC with a new look does.
    pub(super) fn show_cameras(&mut self, out: &mut Outbox) {
        let spots: Vec<_> = self
            .cameras
            .iter()
            .filter_map(|(&player, c)| Some((player, self.spot(c.target)?)))
            .collect();
        for (player, spot) in spots {
            let sees = self
                .tracking
                .trackers
                .get(&spot.world)
                .is_some_and(|t| t.watchers(spot.tracked).contains(&player));
            let Some(camera) = self.cameras.get_mut(&player) else {
                continue;
            };
            let seen = sees.then_some(spot.tracked);
            if seen.is_some() && camera.shown != seen {
                let view = Tracked::Camera {
                    player: camera.player,
                    target: Some(spot.tracked.0),
                };
                out.then(player, view);
            }
            camera.shown = seen;
        }
    }
}
