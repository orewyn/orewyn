//! The facts of where a player moved: into blocks, between dimensions and down.

use orewyn_shared::world::BiomeRegistry;

use super::{block, distance, id, place};
use crate::model::{Deed, Doer};
use crate::vanilla::progress::{Fact, Trigger, TriggerEvent};

/// The events of a move.
pub(super) fn events(
    biomes: &BiomeRegistry,
    event: &impl Fn(Trigger) -> TriggerEvent,
    doer: &Doer,
    deed: &Deed,
) -> Vec<TriggerEvent> {
    // How far the player is now from where the move began.
    let from = |trigger, start: &crate::model::Whereabouts| {
        event(trigger)
            .with("start_position", place(biomes, start))
            .with("distance", distance(start.position, doer.at.position))
    };
    match deed {
        Deed::Entered(state) => vec![event(Trigger::EnterBlock).with("block", block(state))],
        Deed::ChangedDimension { from, to } => vec![
            event(Trigger::ChangedDimension)
                .with("from", id(from))
                .with("to", id(to)),
        ],
        Deed::NetherTravel { start } => vec![from(Trigger::NetherTravel, start)],
        Deed::RodeInLava { start } => vec![from(Trigger::RideEntityInLava, start)],
        Deed::Fell { start } => vec![from(Trigger::FallFromHeight, start)],
        Deed::FellAfterExplosion { impact, cause } => vec![
            from(Trigger::FallAfterExplosion, impact)
                .with("cause", Fact::record([("type", id(cause))])),
        ],
        Deed::SlidDown(state) => {
            vec![event(Trigger::SlideDownBlock).with("block", block(state))]
        }
        Deed::Levitated { start, ticks } => vec![
            event(Trigger::Levitation)
                .with("distance", distance(*start, doer.at.position))
                .with("duration", Fact::Number((*ticks).into())),
        ],
        _ => Vec::new(),
    }
}
