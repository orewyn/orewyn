//! How long each step of the ticks takes, for the benchmarks.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;

/// Time spent in each step since the last read, by the name of the step.
#[derive(Debug, Default)]
pub struct StepTimes(Mutex<BTreeMap<&'static str, u64>>);

impl StepTimes {
    pub(crate) fn add(&self, step: &'static str, took: Duration) {
        let ns = u64::try_from(took.as_nanos()).unwrap_or(u64::MAX);
        if let Ok(mut all) = self.0.lock() {
            let total = all.entry(step).or_default();
            *total = total.saturating_add(ns);
        }
    }

    /// The nanoseconds in each step since the last call.
    #[must_use]
    pub fn take(&self) -> BTreeMap<&'static str, u64> {
        self.0
            .lock()
            .map(|mut all| std::mem::take(&mut *all))
            .unwrap_or_default()
    }
}
