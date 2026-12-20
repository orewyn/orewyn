//! What a swarm observed.

use std::collections::BTreeMap;
use std::time::Duration;

/// The slip bounds past which the run is invalid: the swarm, not the
/// instance, is the bottleneck.
pub const MEDIAN_SLIP_LIMIT: Duration = Duration::from_millis(5);
/// See [`MEDIAN_SLIP_LIMIT`].
pub const P99_SLIP_LIMIT: Duration = Duration::from_millis(25);

/// A packet that failed the codec check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecFailure {
    /// The player.
    pub player: String,
    /// What failed: the state, the packet ID and the reason.
    pub what: String,
}

/// What one player saw. A swarm merges them.
#[derive(Debug, Default)]
pub struct PlayerReport {
    pub(crate) reached_play: bool,
    pub(crate) left: bool,
    pub(crate) disconnected: Vec<String>,
    pub(crate) refused: Vec<String>,
    pub(crate) status_ok: u32,
    pub(crate) status_failed: Vec<String>,
    pub(crate) codec: Vec<CodecFailure>,
    pub(crate) failed: bool,
    pub(crate) join_latency: Vec<Duration>,
    pub(crate) status_latency: Vec<Duration>,
    pub(crate) slip: Vec<Duration>,
    pub(crate) keep_alives: u64,
    pub(crate) packets: u64,
}

/// What the players of a run observed.
#[derive(Debug, Default, Clone)]
pub struct Observed {
    /// Players in the schedule.
    pub players: usize,
    /// Players that reached play at least once.
    pub reached_play: usize,
    /// Players that left on their own (`leave` steps).
    pub left: usize,
    /// Disconnects by the instance, with the reason and how many.
    pub disconnected: BTreeMap<String, usize>,
    /// Joins the instance refused or that failed, with the reason and how many.
    pub refused: BTreeMap<String, usize>,
    /// Status responses received.
    pub status_ok: usize,
    /// Status requests that failed, with the reason and how many.
    pub status_failed: BTreeMap<String, usize>,
    /// Packets that did not decode or encode again to the same bytes.
    pub codec_failures: Vec<CodecFailure>,
    /// Players that ended on an error.
    pub failed_players: usize,
    /// Keep-alives answered.
    pub keep_alives: u64,
    /// Play packets received.
    pub packets: u64,
    /// How long each join took.
    pub join_latency: Vec<Duration>,
    /// How long each status answer took.
    pub status_latency: Vec<Duration>,
    /// How late each step ran against its tick.
    pub slip: Vec<Duration>,
    /// The hash of the schedule.
    pub schedule_hash: u64,
}

/// The quantile of `values` at `per_mille` thousandths (0 for no values).
#[must_use]
pub fn quantile(values: &[Duration], per_mille: usize) -> Duration {
    if values.is_empty() {
        return Duration::ZERO;
    }
    let mut v = values.to_vec();
    v.sort_unstable();
    let i = ((v.len() - 1) * per_mille).div_ceil(1000);
    v.get(i).copied().unwrap_or_default()
}

impl Observed {
    pub(crate) fn merge(&mut self, r: PlayerReport) {
        self.reached_play += usize::from(r.reached_play);
        self.left += usize::from(r.left);
        for d in r.disconnected {
            *self.disconnected.entry(d).or_default() += 1;
        }
        for d in r.refused {
            *self.refused.entry(d).or_default() += 1;
        }
        self.status_ok += r.status_ok as usize;
        for d in r.status_failed {
            *self.status_failed.entry(d).or_default() += 1;
        }
        self.codec_failures.extend(r.codec);
        self.failed_players += usize::from(r.failed);
        self.keep_alives += r.keep_alives;
        self.packets += r.packets;
        self.join_latency.extend(r.join_latency);
        self.status_latency.extend(r.status_latency);
        self.slip.extend(r.slip);
    }

    /// Players the instance disconnected, for any reason.
    #[must_use]
    pub fn disconnected_count(&self) -> usize {
        self.disconnected.values().sum()
    }

    /// The median slip.
    #[must_use]
    pub fn median_slip(&self) -> Duration {
        quantile(&self.slip, 500)
    }

    /// The 99th percentile of the slip.
    #[must_use]
    pub fn p99_slip(&self) -> Duration {
        quantile(&self.slip, 990)
    }

    /// Why the run is invalid, if it is: the swarm, not the instance, was
    /// the bottleneck. An invalid run is never a pass or a fail.
    #[must_use]
    pub fn invalid(&self) -> Option<String> {
        let (median, p99) = (self.median_slip(), self.p99_slip());
        // An unoptimised swarm (a test process) is slower than the limits are
        // meant for; the gate runs the release-speed swarm and keeps them.
        let scale = if cfg!(debug_assertions) { 4 } else { 1 };
        let (median_limit, p99_limit) = (MEDIAN_SLIP_LIMIT * scale, P99_SLIP_LIMIT * scale);
        if median > median_limit {
            Some(format!(
                "median schedule slip {median:?} is over {median_limit:?}: the swarm is the bottleneck"
            ))
        } else if p99 > p99_limit {
            Some(format!(
                "99th percentile schedule slip {p99:?} is over {p99_limit:?}: the swarm is the bottleneck"
            ))
        } else {
            None
        }
    }
}
