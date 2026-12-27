//! The statistics screen's numbers.

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::model::statistics::Stat;
use crate::protocol::generated::play::clientbound::AwardStats;
use crate::protocol::generated::types::{Stat as WireStat, StatValue};
use crate::protocol::{PrefixedVec, VarInt, marker};

/// Sends counters as `award_stats`. One that the registries lack is left out.
pub(super) async fn send(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    changed: &[Stat],
) -> Result<(), EdgeError> {
    let stats = changed
        .iter()
        .filter_map(|(kind, key, value)| {
            let (stat_type, id) = ctx.settings.statistics.of(*kind, key)?;
            Some(StatValue {
                stat: WireStat {
                    stat_type: VarInt(stat_type),
                    value: VarInt(id),
                },
                value: VarInt(*value),
            })
        })
        .collect::<Vec<_>>();
    // The counters of a player are far fewer than the packet may hold.
    let stats = PrefixedVec::new(stats).unwrap_or_default();
    io.send(&AwardStats { stats }).await
}
