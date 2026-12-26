//! The requests of `host:http/send`: where each plugin may send, and the client that
//! sends ([ADR-0374](../../../../docs/adr/ADR-0374-plugins-send-http-requests.md)). A
//! plugin never holds a socket.

mod address;
#[cfg(any(test, feature = "bench"))]
pub(in crate::instance) mod fuzz;
mod send;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use orewyn_shared::world::fetch::{Outcome, Outgoing};
use tokio::runtime::Handle;

use crate::config::Hosts;
use crate::model::Fetcher;

/// Time for a request and its redirects, together.
const TIMEOUT: Duration = Duration::from_secs(10);

struct Client {
    hosts: BTreeMap<String, Hosts>,
    runtime: Handle,
}

/// The sender of the plugins' requests, for the hosts that `hosts` lists. Call it on
/// the runtime.
pub(crate) fn of(hosts: BTreeMap<String, Hosts>) -> Arc<dyn Fetcher> {
    Arc::new(Client {
        hosts,
        runtime: Handle::current(),
    })
}

impl Fetcher for Client {
    fn fetch(&self, plugin: &str, request: Outgoing, done: Box<dyn FnOnce(Outcome) + Send>) {
        let hosts = self.hosts.get(plugin).cloned().unwrap_or_default();
        // Never answer on the caller's thread: it is the tick's, and `done` waits for
        // room in a queue that only the tick empties.
        self.runtime.spawn(async move {
            let outcome = tokio::time::timeout(TIMEOUT, send::send(&hosts, request))
                .await
                .unwrap_or_else(|_| Err("the server did not answer in 10 seconds".to_owned()));
            // It may wait, so it gets a thread that may.
            tokio::task::spawn_blocking(move || done(outcome));
        });
    }
}
