//! Steps onto pressure plates and tripwires.

use orewyn_shared::world::behaviour::{Pos, TouchBox};

use super::{Acts, Intent, Standing};
use crate::kernel::blocks::toucher::Toucher;
use crate::kernel::events::wire::PlayerAct;
use crate::kernel::store::EntityId;

pub(crate) const STEP: &str = "orewyn:player/step-on-block";

/// How high a player's feet may be above the bottom of the block and still press it.
fn area(block: &str) -> Option<TouchBox> {
    let height = match block {
        "minecraft:tripwire" => 0.5,
        b if b.ends_with("_pressure_plate") => 0.25,
        _ => return None,
    };
    Some(TouchBox {
        min: [0.0625, 0.0, 0.0625],
        max: [0.9375, height, 0.9375],
    })
}

impl Acts {
    /// Whether a player who is in the block at `pos` presses it. A player who steps onto a
    /// plate or a wire is left out until plugins allow it, and stays out if they refuse,
    /// until it steps off.
    pub(crate) fn presses(
        &mut self,
        player: EntityId,
        pos: Pos,
        block: &str,
        toucher: &Toucher,
    ) -> bool {
        let Some(area) = area(block) else {
            return true;
        };
        if !toucher.reaches(pos, area) {
            return true;
        }
        self.seen.insert((player, pos));
        if let Some(standing) = self.standing.get(&(player, pos)) {
            return *standing == Standing::Allowed;
        }
        self.standing.insert((player, pos), Standing::Waiting);
        let act = PlayerAct::StepOn {
            block: pos,
            kind: block.to_owned(),
        };
        self.hold(player, act, Intent::Press);
        false
    }

    /// Forgets the plates and wires that no player is on any more.
    pub(crate) fn stepped_off(&mut self) {
        let seen = std::mem::take(&mut self.seen);
        self.standing.retain(|at, _| seen.contains(at));
    }

    pub(super) fn answer(&mut self, player: EntityId, pos: Pos, allowed: bool) {
        if let Some(standing) = self.standing.get_mut(&(player, pos)) {
            *standing = if allowed {
                Standing::Allowed
            } else {
                Standing::Refused
            };
        }
    }
}
