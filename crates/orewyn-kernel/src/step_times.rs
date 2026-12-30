//! How long each step of the ticks takes, for who develops the kernel. Only the
//! `metrics` feature times them: without it this is empty and costs nothing.

use std::collections::BTreeMap;

#[cfg(feature = "metrics")]
use orewyn_model::clock::{Clock as _, SystemClock};
#[cfg(feature = "metrics")]
use std::sync::Mutex;

/// When a step began. Nothing without `metrics`.
#[derive(Clone, Copy)]
pub(crate) struct Began(#[cfg(feature = "metrics")] std::time::Instant);

/// The start of a step.
#[cfg_attr(
    not(feature = "metrics"),
    allow(
        clippy::missing_const_for_fn,
        reason = "reads the clock with `metrics`"
    )
)]
pub(crate) fn begin() -> Began {
    Began(
        #[cfg(feature = "metrics")]
        SystemClock.now(),
    )
}

/// Time spent in each step since the last read, by the name of the step. A name
/// with a dot is a part of the step before the dot.
#[derive(Debug, Default)]
pub struct StepTimes(#[cfg(feature = "metrics")] Mutex<BTreeMap<&'static str, u64>>);

impl StepTimes {
    #[cfg(feature = "metrics")]
    pub(crate) fn add(&self, step: &'static str, began: Began) {
        let ns = u64::try_from(SystemClock.since(began.0).as_nanos()).unwrap_or(u64::MAX);
        if let Ok(mut all) = self.0.lock() {
            let total = all.entry(step).or_default();
            *total = total.saturating_add(ns);
        }
    }

    #[cfg(not(feature = "metrics"))]
    #[allow(
        clippy::unused_self,
        reason = "the callers are the same with and without `metrics`"
    )]
    pub(crate) const fn add(&self, _step: &'static str, _began: Began) {}

    /// Runs `work` and adds its time under `step`.
    pub(crate) fn time<T>(&self, step: &'static str, work: impl FnOnce() -> T) -> T {
        let began = begin();
        let out = work();
        self.add(step, began);
        out
    }

    /// The nanoseconds in each step since the last call. Empty without `metrics`.
    #[must_use]
    pub fn take(&self) -> BTreeMap<&'static str, u64> {
        #[cfg(feature = "metrics")]
        return self
            .0
            .lock()
            .map(|mut all| std::mem::take(&mut *all))
            .unwrap_or_default();
        #[cfg(not(feature = "metrics"))]
        BTreeMap::new()
    }
}
