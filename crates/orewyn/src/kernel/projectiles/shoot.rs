//! `orewyn:player/shoot`, as the plugins are asked it.

use crate::kernel::entity_acts::{Asking, Held, Intent, SHOOT};
use crate::kernel::events::wire::EntityAct;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::Hand;

impl State {
    /// Asks about a shot or a throw of `item`, which sends `projectile` at `speed` blocks per
    /// tick. Returns the speed to use, or `None` when it waits.
    pub(super) fn ask_shoot(
        &mut self,
        player: EntityId,
        (hand, hotbar): (Hand, u8),
        (item, projectile, speed): (&str, &str, f64),
        intent: impl FnOnce(Held) -> Intent,
    ) -> Option<f64> {
        let decided = self.ask_plugins(SHOOT, |st| {
            let world = st.members.get(&player)?.clone();
            let act = EntityAct::Shoot {
                player: st.handles.ensure(player),
                item: item.to_owned(),
                projectile: projectile.to_owned(),
                speed: thousandths(speed),
            };
            let held = st.held_as(player, hand, hotbar);
            Some(Asking {
                player: Some(player),
                world,
                act,
                intent: intent(held),
                loot: Vec::new(),
            })
        })?;
        Some(decided.speed.unwrap_or(speed))
    }
}

/// A speed as `orewyn:player/shoot` says it.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a few blocks per tick"
)]
fn thousandths(speed: f64) -> u32 {
    (speed * 1000.0).round() as u32
}
