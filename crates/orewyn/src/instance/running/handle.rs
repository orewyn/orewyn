//! What a running instance can be asked and told.

use crate::clock::Clock;
use std::net::SocketAddr;
use std::sync::Arc;

use crate::config::Config;
use crate::instance::{Instance, cluster};
use crate::plugin::host::{Host, LoadReport, NativePlugin};

impl Instance {
    /// Runs the checks of the start that need no port: the dependency graph
    /// and the conflict report. The report lists every conflict at once.
    ///
    /// # Errors
    ///
    /// A problem that would stop the start, other than an event conflict.
    pub fn check_plugins(
        config: &Config,
        natives: Vec<Box<dyn NativePlugin>>,
    ) -> Result<crate::plugin::Report, crate::plugin::host::BootError> {
        Host::check_plugins(&config.plugins, &config.events, natives)
    }

    /// Spawns, moves or removes an entity that is no player, at the end of the running tick.
    pub fn entity(&self, op: crate::kernel::EntityOp) {
        self.host.entity(op);
    }

    /// What loaded and what did not.
    #[must_use]
    pub fn load_report(&self) -> &LoadReport {
        self.host.report()
    }

    /// The kernel's counters, such as plugins disabled at run time.
    #[must_use]
    pub fn kernel_stats(&self) -> Arc<crate::kernel::KernelStats> {
        self.host.stats()
    }

    /// How many players have reached play, also while the tick loop holds.
    #[cfg(feature = "harness")]
    #[must_use]
    pub(crate) fn joins_queued(&self) -> u64 {
        self.console.joins_queued()
    }

    /// How many scripted actions the players have said are queued.
    #[cfg(feature = "harness")]
    pub(crate) fn barriers_queued(&self) -> u64 {
        self.console.barriers_queued()
    }

    /// How many logins the edge has queued for the kernel.
    #[cfg(feature = "harness")]
    pub(crate) fn logins_queued(&self) -> u64 {
        self.console.logins_queued()
    }

    /// Whether the edge has told the kernel that the player left.
    #[cfg(feature = "harness")]
    pub(crate) fn has_left(&self, uuid: uuid::Uuid) -> bool {
        self.console.has_left(uuid)
    }

    /// The bound address: the game port, or the link port of a game instance.
    #[must_use]
    pub const fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    /// Whether this game instance is linked to the service instance of
    /// `cluster.service`, and every change. Always `false` without one.
    #[must_use]
    // test surface: tests wait for the link before they join.
    pub fn service_linked(&self) -> tokio::sync::watch::Receiver<bool> {
        self.service.clone()
    }

    /// Where a game instance writes to the service instance of
    /// `cluster.service`; `None` without one.
    #[must_use]
    pub fn outbox(&self) -> Option<cluster::Outbox> {
        self.outbox.clone()
    }

    /// The clock that the instance reads the time from.
    #[must_use]
    pub fn clock(&self) -> Arc<dyn Clock> {
        Arc::clone(&self.clock)
    }
}
