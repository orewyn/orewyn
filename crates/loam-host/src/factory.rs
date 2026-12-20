//! Making the copies of a world-scope plugin.

use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex};

use loam_kernel::{CopyFactory, PluginInstance, PluginSlot, ScopeContext, WorldPlugin};

use crate::cell::{Cell, Routes, WasmPlugin};
use crate::copy::Shared;

/// A plugin that started: one slot, or the maker of its world copies.
pub enum Started {
    Slot(PluginSlot),
    World(WorldPlugin),
}

/// Makes the copies of one world-scope plugin.
pub struct WasmFactory {
    /// What every copy shares.
    pub shared: Arc<Shared>,
    /// Where the copies register for contract routing.
    pub routes: Arc<Routes>,
}

impl CopyFactory for WasmFactory {
    fn start(&self, context: &ScopeContext) -> Result<Box<dyn PluginInstance>, String> {
        let traps = Arc::new(AtomicU32::new(0));
        let cell = Arc::new(Mutex::new(Cell::new(
            Arc::clone(&self.shared),
            Arc::clone(&traps),
            context.clone(),
        )?));
        if let Ok(mut m) = self.routes.0.write() {
            m.insert(context.world.clone(), Arc::clone(&cell));
        }
        Ok(Box::new(WasmPlugin {
            cell,
            traps,
            route: Some((Arc::clone(&self.routes), context.world.clone())),
        }))
    }
}
