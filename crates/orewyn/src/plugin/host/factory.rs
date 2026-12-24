//! Making the copies of a world-scope plugin.

use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex};

use crate::kernel::{CopyFactory, PluginInstance, PluginSlot, ScopeContext, WorldPlugin};

use crate::plugin::host::cell::{Cell, Routes};
use crate::plugin::host::copy::Shared;
use crate::plugin::host::routed::route_key;
use crate::plugin::host::wasm_plugin::WasmPlugin;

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
    /// Whether the plugin exports the merge and split hooks.
    pub hooks: bool,
}

impl CopyFactory for WasmFactory {
    fn start(&self, context: &ScopeContext) -> Result<Box<dyn PluginInstance>, String> {
        let traps = Arc::new(AtomicU32::new(0));
        let cell = Arc::new(Mutex::new(Cell::new(
            Arc::clone(&self.shared),
            Arc::clone(&traps),
            context.clone(),
        )?));
        let key = route_key(&context.world, context.region.map_or(0, |r| r.0));
        if let Ok(mut m) = self.routes.0.write() {
            m.insert(key.clone(), Arc::clone(&cell));
        }
        Ok(Box::new(WasmPlugin {
            cell,
            traps,
            route: Some((Arc::clone(&self.routes), key)),
            hooks: self.hooks,
        }))
    }
}
