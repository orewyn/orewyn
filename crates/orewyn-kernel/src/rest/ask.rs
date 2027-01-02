//! What plugins decide about sleeping and respawn points: `orewyn:player/wake` and
//! `respawn-point` ([ADR-0419](../../../../docs/adr/ADR-0419-plugins-decide-sleep.md)). What no
//! plugin watches happens at once; what one watches waits for the next tick.

use orewyn_shared::world::behaviour::Pos;

use crate::model::RespawnPoint;

use crate::kernel::events::chain::{Applied, New};
use crate::kernel::events::wire::{Body, RestAct, RestCall, WakeReason};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

const WAKE: &str = "orewyn:player/wake";
const POINT: &str = "orewyn:player/respawn-point";

/// Something that waits for the plugins.
#[derive(Debug)]
pub struct Asked {
    pub(super) player: EntityId,
    world: String,
    block: Pos,
    act: RestAct,
}

impl State {
    /// A player clicked an anchor that may be its respawn point.
    pub(super) fn ask_respawn_point(&mut self, player: EntityId, point: RespawnPoint) {
        if !self.rest.is_point(player, &point) && self.watched(POINT) {
            let (world, pos) = (point.dimension.clone(), point.pos);
            self.hold(player, &world, pos, RestAct::RespawnPoint);
        } else {
            self.set_respawn_point(player, point);
        }
    }

    /// A sleeper asks to get up, or has to. Only its own wish can be refused.
    pub(crate) fn get_up(&mut self, player: EntityId, reason: WakeReason) {
        let Some(asleep) = self.rest.asleep.get(&player) else {
            return;
        };
        let (world, bed) = (asleep.world.clone(), asleep.bed);
        let watched = self.watched(WAKE);
        if watched {
            self.hold(player, &world, bed, RestAct::Wake(reason));
        }
        if !watched || reason != WakeReason::Asked {
            self.leave_bed(player);
        }
    }

    fn hold(&mut self, player: EntityId, world: &str, block: Pos, act: RestAct) {
        // A click repeated within a tick asks once.
        let asked = self
            .rest
            .asked
            .iter()
            .any(|a| a.player == player && a.act == act && a.block == block);
        if !asked {
            self.rest.asked.push(Asked {
                player,
                world: world.to_owned(),
                block,
                act,
            });
        }
    }

    /// The events of what the last tick held back or did.
    pub(crate) fn rest_events(&mut self) -> Vec<New> {
        std::mem::take(&mut self.rest.asked)
            .into_iter()
            .map(|a| {
                let event = match a.act {
                    RestAct::Wake(_) => WAKE,
                    RestAct::RespawnPoint => POINT,
                };
                New {
                    event: event.into(),
                    body: Body::Rest(RestCall {
                        player: self.handles.ensure(a.player),
                        block: a.block,
                        act: a.act,
                    }),
                    world: self.world_names.share(&a.world),
                    reply: None,
                }
            })
            .collect()
    }

    /// Does what nothing cancelled, if it still can be done.
    pub(crate) fn apply_rest(&mut self, world: &str, call: &RestCall) -> Applied {
        // Who had to get up is up already, wherever it is now.
        if matches!(call.act, RestAct::Wake(why) if why != WakeReason::Asked) {
            return Applied::Ok(Vec::new());
        }
        let player = self
            .handles
            .resolve(call.player)
            .filter(|p| self.members.get(p).is_some_and(|w| w == world));
        let Some(player) = player else {
            return Applied::Refused("the player left the world".to_owned());
        };
        let done = match call.act {
            RestAct::RespawnPoint => self.apply_respawn_point(player, world, call.block),
            RestAct::Wake(_) => {
                self.leave_bed(player);
                Ok(())
            }
        };
        match done {
            Ok(()) => Applied::Ok(Vec::new()),
            Err(why) => Applied::Refused(why.to_owned()),
        }
    }

    fn apply_respawn_point(
        &mut self,
        player: EntityId,
        world: &str,
        pos: Pos,
    ) -> Result<(), &'static str> {
        let anchor = self.name_of_block(world, pos) == Some("minecraft:respawn_anchor")
            && self.charges(world, pos) > 0;
        if !anchor {
            return Err("the block is gone");
        }
        let point = self.point_here(player, world, pos);
        self.set_respawn_point(player, point);
        Ok(())
    }
}
