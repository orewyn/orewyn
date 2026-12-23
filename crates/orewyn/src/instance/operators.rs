//! What an operator does with a running instance.

use std::net::SocketAddr;

use super::Instance;

impl Instance {
    /// Runs a command line at operator level 4, as standard input does.
    pub fn command(&self, line: &str) {
        self.console.console(line.to_owned());
    }

    /// The address of the metrics endpoint, when the config turns it on.
    #[must_use]
    pub const fn metrics_addr(&self) -> Option<SocketAddr> {
        self.admin.metrics_addr()
    }

    /// The address of RCON, when the config turns it on.
    #[must_use]
    pub const fn rcon_addr(&self) -> Option<SocketAddr> {
        self.admin.rcon_addr()
    }

    /// The address of the HTTP listener of the plugins, when the config turns it on.
    #[must_use]
    pub const fn http_addr(&self) -> Option<SocketAddr> {
        self.admin.http_addr()
    }
}
