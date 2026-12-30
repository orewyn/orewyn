//! `projectile-strike` and `strike-outcome` of `orewyn:block/behaviour`, apart from the copy
//! of the plugin, as `footstep` is.

use wasmtime::component::{ComponentType, Lift, Lower};

use crate::kernel::{Strike, StrikeOutcome};
use crate::plugin::host::host_level::WitWorld;

#[derive(ComponentType, Lower)]
#[component(record)]
pub(crate) struct WitStrike {
    at: u64,
    face: u8,
    point: (f64, f64, f64),
    projectile: String,
    speed: f64,
    burns: bool,
    #[component(name = "may-interact")]
    may_interact: bool,
    #[component(name = "breaks-blocks")]
    breaks_blocks: bool,
    shooter: Option<WitWorld>, // A handle record has the shape of a world handle.
}

impl From<&Strike> for WitStrike {
    fn from(strike: &Strike) -> Self {
        let [x, y, z] = strike.point;
        Self {
            at: strike.at,
            face: strike.face,
            point: (x, y, z),
            projectile: strike.projectile.clone(),
            speed: strike.speed,
            burns: strike.burns,
            may_interact: strike.may_interact,
            breaks_blocks: strike.breaks_blocks,
            shooter: strike.shooter.map(Into::into),
        }
    }
}

#[derive(ComponentType, Lift)]
#[component(variant)]
pub(crate) enum WitOutcome {
    #[component(name = "nothing")]
    Nothing,
    #[component(name = "prime")]
    Prime,
    #[component(name = "break-block")]
    Break,
    #[component(name = "rang")]
    Rang,
    #[component(name = "signal")]
    Signal(u8),
}

impl From<WitOutcome> for StrikeOutcome {
    fn from(outcome: WitOutcome) -> Self {
        match outcome {
            WitOutcome::Nothing => Self::Nothing,
            WitOutcome::Prime => Self::Prime,
            WitOutcome::Break => Self::Break,
            WitOutcome::Rang => Self::Rang,
            WitOutcome::Signal(strength) => Self::Signal(strength),
        }
    }
}
