//! systemd is there only on Unix.

use tokio_util::sync::CancellationToken;

use super::probe::State;
use crate::clock::Clock;

/// Never made.
pub(super) enum Systemd {}

impl Systemd {
    pub(super) const fn from_env() -> Option<Self> {
        None
    }

    pub(super) fn stopping(&self) {
        match *self {}
    }

    pub(super) async fn report(&self, _: &State, _: &CancellationToken, _: &dyn Clock) {
        match *self {}
    }
}
