//! Native foundations: Rust plugins compiled into the binary. They take
//! the same manifest and the same registry as WebAssembly plugins.

use std::sync::Arc;

use orewyn_contracts::Registry;
use orewyn_kernel::PluginInstance;
use orewyn_plugin::PluginId;

/// What a native foundation may use when it starts.
pub struct NativeContext {
    /// Its plugin ID.
    pub plugin: PluginId,
    /// The registry, to provide contracts into with the generated `provide` functions.
    pub registry: Arc<Registry>,
}

/// A foundation written in Rust.
pub trait NativeFoundation: Send {
    /// The manifest, in the TOML of a package's `orewyn:manifest` section.
    fn manifest(&self) -> &str;

    /// Starts the foundation: registers what it provides and returns the
    /// part that the kernel ticks.
    ///
    /// # Errors
    ///
    /// A reason for the log; the foundation and its dependents stay off.
    fn start(self: Box<Self>, ctx: &NativeContext) -> Result<Box<dyn PluginInstance>, String>;
}

/// A native foundation that only provides contracts and has no tick.
pub struct Idle;

impl PluginInstance for Idle {
    fn tick(
        &mut self,
        _: &orewyn_kernel::TickInput,
    ) -> Result<orewyn_kernel::TickOutput, orewyn_kernel::PluginFault> {
        Ok(orewyn_kernel::TickOutput::default())
    }

    fn take_traps(&mut self) -> u32 {
        0
    }
}
