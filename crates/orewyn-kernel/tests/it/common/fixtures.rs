//! Native handlers and void temporary worlds for the world tests.

use std::sync::Arc;
use std::sync::atomic::AtomicU32;

use orewyn_contracts::contracts::Handle;
use orewyn_kernel::{CopyRequest, PluginFault, Sender, TickInput, TickOutput, Worlds};

use super::common::Native;

/// A void temporary world with a spawn point.
pub trait CreateVoid {
    fn create_void(
        &self,
        by: &Sender<'_>,
        id: &str,
        spawn: (f64, f64, f64),
    ) -> Result<Handle, String>;
}

impl CreateVoid for Worlds {
    fn create_void(
        &self,
        by: &Sender<'_>,
        id: &str,
        spawn: (f64, f64, f64),
    ) -> Result<Handle, String> {
        self.create(by, id, Some(spawn), CopyRequest::default())
    }
}

pub fn native(
    traps: Arc<AtomicU32>,
    f: impl FnMut(&TickInput) -> Result<TickOutput, PluginFault> + Send + 'static,
) -> Native {
    Native {
        handler: Box::new(f),
        traps,
        signal: None,
        ticks: false,
    }
}
