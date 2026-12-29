//! Native plugins: Rust plugins compiled into the binary. They take
//! the same manifest and the same registry as WebAssembly plugins.

use std::sync::Arc;

use crate::kernel::PluginInstance;
use crate::plugin::PluginId;
use crate::plugin::contracts::Registry;

/// What a native plugin may use when it starts.
pub struct NativeContext {
    /// Its plugin ID.
    pub plugin: PluginId,
    /// The registry, to provide contracts into with the generated `provide` functions.
    pub registry: Arc<Registry>,
}

/// A plugin written in Rust.
pub trait NativePlugin: Send {
    /// The manifest, in the TOML of a package's `orewyn:manifest` section.
    fn manifest(&self) -> &str;

    /// The registry entries and tags that the plugin adds: the path of each file of a data
    /// pack and its JSON, as the `data` folder of a package holds them.
    fn data(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    /// Starts the plugin: registers what it provides and returns the
    /// part that the kernel ticks.
    ///
    /// # Errors
    ///
    /// A reason for the log; the plugin and its dependents stay off.
    fn start(self: Box<Self>, ctx: &NativeContext) -> Result<Box<dyn PluginInstance>, String>;
}

/// A native plugin that only provides contracts and has no tick.
pub struct Idle;

impl PluginInstance for Idle {
    fn tick(
        &mut self,
        _: crate::kernel::TickInput,
    ) -> Result<crate::kernel::TickOutput, crate::kernel::PluginFault> {
        Ok(crate::kernel::TickOutput::default())
    }

    fn take_traps(&mut self) -> u32 {
        0
    }

    fn report_traps(&mut self, _: &crate::kernel::TrapSignal) {}
}
