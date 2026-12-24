//! Copy factories, native handlers and void temporary worlds for the world tests.

use std::sync::Arc;
use std::sync::atomic::AtomicU32;

use orewyn::plugin::contracts::Handle;
use orewyn::kernel::{
    CopyFactory, CopyRequest, PluginFault, PluginInstance, ScopeContext, Sender, TickInput,
    TickOutput, Worlds,
};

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

/// Makes a copy from a closure that gets the world of the copy.
pub struct Maker<F>(pub F);

impl<F> CopyFactory for Maker<F>
where
    F: Fn(&ScopeContext) -> Native + Send,
{
    fn start(&self, c: &ScopeContext) -> Result<Box<dyn PluginInstance>, String> {
        Ok(Box::new((self.0)(c)))
    }
}

pub fn native(
    traps: Arc<AtomicU32>,
    f: impl FnMut(&TickInput) -> Result<TickOutput, PluginFault> + Send + 'static,
) -> Native {
    Native {
        handler: Box::new(f),
        traps,
    }
}
