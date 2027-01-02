//! What plugins decide before a bolt comes down: `orewyn:world/lightning-strike`. A strike
//! that no plugin watches happens at once; a watched one waits for the next tick.

use super::bolt::block_at;
use crate::kernel::events::chain::{Applied, New};
use crate::kernel::events::resolve::Resolution;
use crate::kernel::events::wire::{Body, Datum, LightningCall, LightningCause};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::SoundCategory;

/// The event of a strike.
const STRIKE: &str = "orewyn:world/lightning-strike";
const THUNDER_VOLUME: f32 = 5.0;

/// What brings a bolt down, with what comes with it.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Cause {
    /// The storm, which now and then leaves a skeleton trap.
    Weather {
        trap: bool,
    },
    /// A trident of `by`, which thunders.
    Channeling {
        by: Option<EntityId>,
        category: SoundCategory,
    },
    Command,
    /// The harmless bolt of a trap that springs.
    Spring,
    /// `host:blocks/write`. Plugins hear it as a command's.
    Plugin {
        harmless: bool,
    },
}

/// A strike that waits for the plugins.
#[derive(Debug)]
pub struct Asked {
    number: u64,
    pub(super) world: String,
    at: [f64; 3],
    cause: Cause,
}

impl State {
    /// A bolt is about to come down at `at`.
    pub(crate) fn lightning_strikes(&mut self, world: &str, at: [f64; 3], cause: Cause) {
        if !self.watched(STRIKE) {
            return self.bring_down(world, at, cause, None);
        }
        let lightning = &mut self.weather.lightning;
        let number = lightning.made.next(world);
        lightning.asked.push(Asked {
            number,
            world: world.to_owned(),
            at,
            cause,
        });
    }

    /// `harmless` is what the plugins decided; without a decision, the cause does.
    fn bring_down(&mut self, world: &str, at: [f64; 3], cause: Cause, harmless: Option<bool>) {
        let of_cause = match cause {
            Cause::Weather { trap } => trap,
            Cause::Channeling { .. } | Cause::Command => false,
            Cause::Spring => true,
            Cause::Plugin { harmless } => harmless,
        };
        let visual_only = harmless.unwrap_or(of_cause);
        let by = match cause {
            Cause::Channeling { by, .. } => by,
            _ => None,
        };
        if matches!(cause, Cause::Weather { trap: true }) {
            self.set_trap(world, at.map(f64::floor));
        }
        self.summon_lightning(world, at, visual_only, by);
        if let Cause::Channeling { category, .. } = cause {
            let sound = "item.trident.thunder";
            self.sound_near(world, at, sound, category, (THUNDER_VOLUME, 1.0));
        }
    }

    /// The events of the strikes that the last tick held back.
    pub(crate) fn lightning_events(&mut self) -> Vec<New> {
        let lightning = &mut self.weather.lightning;
        // What still waits for an answer here was cancelled.
        lightning.offered = std::mem::take(&mut lightning.asked);
        lightning
            .offered
            .iter()
            .map(|a| {
                let position = block_at(a.at);
                let cause = match a.cause {
                    Cause::Weather { .. } => LightningCause::Weather,
                    Cause::Channeling { .. } => LightningCause::Channeling,
                    Cause::Command | Cause::Plugin { .. } => LightningCause::Command,
                    Cause::Spring => LightningCause::Trap,
                };
                New {
                    event: STRIKE.into(),
                    body: Body::Lightning(LightningCall {
                        position,
                        cause,
                        number: a.number,
                    }),
                    world: self.world_names.share(&a.world),
                    reply: None,
                }
            })
            .collect()
    }

    /// Brings down a strike that nothing cancelled.
    pub(crate) fn apply_lightning(
        &mut self,
        world: &str,
        call: &LightningCall,
        res: &Resolution,
    ) -> Applied {
        let offered = &mut self.weather.lightning.offered;
        let Some(index) = offered
            .iter()
            .position(|a| a.world == world && a.number == call.number)
        else {
            return Applied::Refused("the strike is gone".to_owned());
        };
        let a = offered.remove(index);
        let harmless = res.fields.iter().find(|f| f.field == "harmless");
        let harmless = harmless.and_then(|f| match f.values.first() {
            Some(Datum::Int(v)) => Some(*v != 0),
            _ => None,
        });
        self.bring_down(&a.world, a.at, a.cause, harmless);
        Applied::Ok(Vec::new())
    }
}
