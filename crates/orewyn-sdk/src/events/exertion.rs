//! `orewyn:player/exertion`: what one player did since the last event that costs food. Each value
//! is the exhaustion that vanilla charges for that cause. In vanilla, 4 exhaustion cost one point
//! of saturation or food. Each player gets at most one event in a tick. There is none in creative
//! or spectator mode, and none in a tick without such an action. React to it.

use super::{Event, Raised};
use crate::handles::PlayerHandle;

/// `orewyn:player/exertion`: what one player did since the last event that costs food. Each value
/// is the exhaustion that vanilla charges for that cause. In vanilla, 4 exhaustion cost one point
/// of saturation or food. Each player gets at most one event in a tick. There is none in creative
/// or spectator mode, and none in a tick without such an action. React to it.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerExertion {
    /// The player.
    pub player: PlayerHandle,
    /// Jumping, more while sprinting.
    pub jump: f32,
    /// Sprinting on the ground.
    pub sprint: f32,
    /// Swimming, diving and wading.
    pub swim: f32,
    /// Breaking blocks.
    pub mine: f32,
    /// Attacking.
    pub attack: f32,
    /// Being hurt, by the damage type.
    pub hurt: f32,
    /// The lunge of an enchanted spear.
    pub lunge: f32,
    /// Status effects, such as `minecraft:hunger`.
    pub effect: f32,
}

impl PlayerExertion {
    /// All causes together.
    #[must_use]
    pub fn total(&self) -> f32 {
        self.jump
            + self.sprint
            + self.swim
            + self.mine
            + self.attack
            + self.hurt
            + self.lunge
            + self.effect
    }

    pub(crate) fn from_payload(payload: &[u8]) -> Option<Self> {
        let (player, rest) = super::progress::player(payload)?;
        let (chunks, _) = rest.as_chunks::<4>();
        let &[jump, sprint, swim, mine, attack, hurt, lunge, effect] = chunks else {
            return None;
        };
        let amount = f32::from_le_bytes;
        Some(Self {
            player,
            jump: amount(jump),
            sprint: amount(sprint),
            swim: amount(swim),
            mine: amount(mine),
            attack: amount(attack),
            hurt: amount(hurt),
            lunge: amount(lunge),
            effect: amount(effect),
        })
    }
}

impl Event for PlayerExertion {
    const NAME: &'static str = "orewyn:player/exertion";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::PlayerExertion(e) => Some(e),
            _ => None,
        }
    }
}
