//! What an operator does with a running instance.

use std::net::SocketAddr;

use crate::instance::health::Health;
use crate::model::EdgeLink;
use crate::model::command::Suggestions;
use tokio::sync::oneshot;

use super::Instance;

impl Instance {
    /// Runs a command line at operator level 4, as standard input does.
    pub fn command(&self, line: &str) {
        self.console.console(line.to_owned());
    }

    /// What a console asks for completions, from its own thread.
    #[must_use]
    pub fn completer(&self) -> Completer {
        Completer(self.console.clone())
    }

    /// The address of the metrics endpoint, when the config turns it on.
    #[must_use]
    pub const fn metrics_addr(&self) -> Option<SocketAddr> {
        self.metrics.address()
    }

    /// The address of the health listener, when the config turns it on.
    #[must_use]
    pub fn health_addr(&self) -> Option<SocketAddr> {
        self.health.as_ref().map(Health::address)
    }

    /// The address of RCON, when the config turns it on.
    #[must_use]
    pub const fn rcon_addr(&self) -> Option<SocketAddr> {
        self.admin.rcon_addr()
    }

    /// The address of the Query listener, when the config turns it on.
    #[must_use]
    pub const fn query_addr(&self) -> Option<SocketAddr> {
        self.admin.query_addr()
    }

    /// The address of the management protocol, when it is on.
    #[must_use]
    pub const fn management_addr(&self) -> Option<SocketAddr> {
        self.admin.management_addr()
    }

    /// The address of the HTTP listener of the plugins, when the config turns it on.
    #[must_use]
    pub const fn http_addr(&self) -> Option<SocketAddr> {
        self.admin.http_addr()
    }
}

/// Completes console lines as the client's Tab key does for players.
#[derive(Debug, Clone)]
pub struct Completer(EdgeLink);

impl Completer {
    /// The completions of the last word of `line`, answered at the next tick.
    #[must_use]
    pub fn complete(&self, line: &str) -> oneshot::Receiver<Suggestions> {
        self.0.console_complete(line.to_owned())
    }
}
