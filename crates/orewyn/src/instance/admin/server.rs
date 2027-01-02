//! The management protocol, which is served before the worlds load and until
//! after the last save.

use std::net::SocketAddr;
use std::sync::Arc;

use crate::model::access::{Access, Notices};
use crate::model::{EdgeLink, Notice};
use tokio_util::sync::{CancellationToken, DropGuard};
use tokio_util::task::TaskTracker;

use super::{Listeners, off_loopback};
use crate::instance::management::{self, Control};

/// The management listener while it runs.
pub(crate) struct ManagementServer {
    pub(super) address: Option<SocketAddr>,
    control: Option<Arc<Control>>,
    pub(super) notices: Notices,
    pub(super) stop: CancellationToken,
    pub(super) tasks: TaskTracker,
    /// Ends the listener of a start that fails.
    _cancel: DropGuard,
}

impl ManagementServer {
    /// Calls are answered from now on.
    pub(crate) fn started(&self) {
        if let Some(control) = &self.control {
            control.set_started();
            self.notices.send(vec![Notice::Started]);
        }
    }
}

impl Listeners {
    /// Starts serving the management protocol, if it is on.
    pub(crate) fn serve_management(
        &mut self,
        kernel: EdgeLink,
        access: Arc<Access>,
        front: bool,
    ) -> ManagementServer {
        let notices = access.notices().clone();
        let stop = CancellationToken::new();
        let tasks = TaskTracker::new();
        let (mut address, mut control) = (None, None);
        if let Some((listener, loaded)) = self.management.take() {
            address = listener.local_addr().ok();
            if let Some(addr) = address {
                tracing::info!(
                    server.address = %addr.ip(),
                    server.port = addr.port(),
                    "management protocol listening"
                );
                if !loaded.encrypted() && off_loopback(addr) {
                    tracing::warn!(
                        server.address = %addr.ip(),
                        server.port = addr.port(),
                        "management.tls is off and management.bind is not a loopback address: \
                         whoever is on the path reads the secret"
                    );
                }
            }
            let shared = Arc::new(Control::new(loaded.heartbeat, Arc::clone(&self.clock)));
            control = Some(Arc::clone(&shared));
            tasks.spawn(management::serve(
                listener,
                loaded,
                management::Links {
                    kernel,
                    access,
                    control: shared,
                    front,
                    follow: crate::instance::logging::follow::Follow::default(),
                },
                stop.clone(),
                tasks.clone(),
            ));
        }
        ManagementServer {
            address,
            control,
            notices,
            _cancel: stop.clone().drop_guard(),
            stop,
            tasks,
        }
    }
}
