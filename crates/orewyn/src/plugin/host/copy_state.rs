//! The `orewyn:lifecycle` calls of a copy: save and restore.

use crate::kernel::PluginFault;
use crate::kernel::reload::StateEntry;

use crate::plugin::host::copy::Copy;
use crate::plugin::host::deadline::arm;
use crate::plugin::host::lifecycle::{MIGRATE, STATE, WitEntry};

impl Copy {
    /// Whether the plugin exports an interface.
    pub fn exports(&mut self, interface: &str, version: &str) -> bool {
        self.instance
            .get_export_index(&mut self.store, None, &format!("{interface}@{version}"))
            .is_some()
    }

    /// Whether the plugin exports the state hooks.
    pub fn has_state(&mut self) -> bool {
        self.instance
            .get_export_index(&mut self.store, None, STATE)
            .is_some()
    }

    fn hook_index(
        &mut self,
        interface: &str,
        name: &str,
    ) -> Result<wasmtime::component::ComponentExportIndex, String> {
        let iface = self
            .instance
            .get_export_index(&mut self.store, None, interface)
            .ok_or_else(|| format!("the plugin exports no {interface}"))?;
        self.instance
            .get_export_index(&mut self.store, Some(&iface), name)
            .ok_or_else(|| format!("{interface} has no `{name}`"))
    }

    /// Calls `save` and returns the entries.
    ///
    /// # Errors
    ///
    /// `Err(Trap)` if the call trapped, `Err(Failed)` if the plugin returned an
    /// error or more than `state_max` bytes.
    pub fn save(&mut self) -> Result<Vec<StateEntry>, PluginFault> {
        let idx = self
            .hook_index(STATE, "save")
            .map_err(PluginFault::Failed)?;
        let func = self
            .instance
            .get_typed_func::<(), (Result<Vec<WitEntry>, String>,)>(&mut self.store, idx)
            .map_err(|e| PluginFault::Failed(format!("{e:#}")))?;
        let _running = arm(&mut self.store, &self.shared);
        let (result,) = func
            .call(&mut self.store, ())
            .map_err(|e| PluginFault::Trap(format!("save trapped: {}", e.root_cause())))?;
        let entries: Vec<StateEntry> = result
            .map_err(|e| PluginFault::Failed(format!("save returned an error: {e}")))?
            .into_iter()
            .map(StateEntry::from)
            .collect();
        let bytes = crate::plugin::host::lifecycle::size_of(&entries);
        if bytes > self.shared.state_max {
            return Err(PluginFault::Failed(format!(
                "save returned {bytes} bytes, over plugin-reload.state-max-mib"
            )));
        }
        Ok(entries)
    }

    /// Calls `restore` with the entries of an earlier save.
    ///
    /// # Errors
    ///
    /// The plugin's error, or a trap.
    pub fn restore(&mut self, from: &str, entries: &[StateEntry]) -> Result<(), String> {
        let idx = self.hook_index(STATE, "restore")?;
        let func = self
            .instance
            .get_typed_func::<(String, Vec<WitEntry>), (Result<(), String>,)>(&mut self.store, idx)
            .map_err(|e| format!("{e:#}"))?;
        let _running = arm(&mut self.store, &self.shared);
        let wit: Vec<WitEntry> = entries.iter().map(WitEntry::from).collect();
        let (result,) = func
            .call(&mut self.store, (from.to_owned(), wit))
            .map_err(|e| format!("restore trapped: {}", e.root_cause()))?;
        result.map_err(|e| format!("restore returned an error: {e}"))
    }

    /// Calls `migrate` on the rows of one component.
    ///
    /// # Errors
    ///
    /// The plugin's error, a trap or a missing hook.
    pub fn migrate(
        &mut self,
        component: &str,
        from: u32,
        rows: u32,
        bytes: &[u8],
    ) -> Result<Vec<u8>, String> {
        let idx = self.hook_index(MIGRATE, "migrate")?;
        let func = self
            .instance
            .get_typed_func::<(String, u32, u32, Vec<u8>), (Result<Vec<u8>, String>,)>(
                &mut self.store,
                idx,
            )
            .map_err(|e| format!("{e:#}"))?;
        let _running = arm(&mut self.store, &self.shared);
        let (result,) = func
            .call(
                &mut self.store,
                (component.to_owned(), from, rows, bytes.to_vec()),
            )
            .map_err(|e| format!("migrate trapped: {}", e.root_cause()))?;
        result
    }
}
