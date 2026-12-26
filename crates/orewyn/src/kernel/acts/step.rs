//! Steps onto pressure plates, tripwires and farmland.

use orewyn_shared::world::behaviour::{BlockView, Pos, TouchBox};
use orewyn_shared::world::ticks::TickRandom;

use super::{Acts, Intent, Standing};
use crate::kernel::blocks::toucher::Toucher;
use crate::kernel::events::wire::PlayerAct;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::plugin::Part;

pub(crate) const STEP: &str = "orewyn:player/step-on-block";
const FARMLAND: &str = "minecraft:farmland";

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

impl State {
    /// A player lands after falling `fallen` blocks: farmland turns to dirt, as vanilla's
    /// `FarmBlock.fallOn`.
    ///
    /// `ponytail:` players only. Upgrade path: the fall of the other entities.
    pub(crate) fn trample(&mut self, player: EntityId, at: [f64; 3], fallen: f64) {
        if fallen <= 0.5 || !self.cfg.parts.on(Part::Growth) {
            return;
        }
        // The block 0.2 below the feet, vanilla's `getOnPos`.
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a block coordinate; saturates"
        )]
        let pos = [at[0], at[1] - 0.2, at[2]].map(|v| v.floor() as i32);
        if self.block_name_at(player, pos).as_deref() != Some(FARMLAND) {
            return;
        }
        let [x, y, z] = pos.map(|c| i64::from(c).cast_unsigned());
        let random = TickRandom::new(&[self.tick, player.0, x, y, z]).next_u64();
        #[expect(clippy::cast_precision_loss, reason = "Java float arithmetic")]
        let chance = (random >> 40) as f64 / f64::from(1_u32 << 24);
        if chance >= fallen - 0.5 {
            return;
        }
        if self.watched(STEP) {
            let act = PlayerAct::StepOn {
                block: pos,
                kind: FARMLAND.to_owned(),
            };
            self.acts.hold(player, act, Intent::Trample);
        } else {
            self.turn_to_dirt(player, pos);
        }
    }

    pub(super) fn turn_to_dirt(&mut self, player: EntityId, pos: Pos) {
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        let dirt = self.chunks.get(&world).and_then(|chunks| {
            (chunks.registry()?.block_name(chunks.state(pos)?) == Some(FARMLAND))
                .then(|| chunks.registry()?.state_id("minecraft:dirt", &[]))?
        });
        if let Some(dirt) = dirt {
            self.write_blocks(&world, &[(pos, dirt)], true);
        }
    }
}
