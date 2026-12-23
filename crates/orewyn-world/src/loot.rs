//! The loot tables of the instance, as the plugin host sees them. The vanilla
//! providers implement it ([ADR 0672](../../../docs/adr/0672-plugins-edit-loot-tables-through-keyed-edits.md)).

/// Why a call was refused, in words for the plugin author.
pub type Refused = alloc::string::String;

/// Loot tables that plugins read, edit and roll.
///
/// Edits are kept for each plugin and keyed, so doing one again changes nothing.
pub trait LootBook: core::fmt::Debug + Send + Sync {
    /// Reads the tables now, so that the first call of a plugin does not stall a tick.
    ///
    /// # Errors
    /// When the vanilla data cannot be read.
    fn load(&self) -> Result<(), Refused>;

    /// The vanilla table `table`, as JSON, without any edit.
    ///
    /// # Errors
    /// When there is no such table.
    fn vanilla(&self, table: &str) -> Result<alloc::string::String, Refused>;

    /// Adds `table`, or replaces it, with `json` in the form of vanilla's data.
    ///
    /// # Errors
    /// When the JSON is not a table that the engine can run.
    fn set(&self, plugin: &str, table: &str, json: &str) -> Result<(), Refused>;

    /// Appends the pool `json` to `table`. `name` tells the plugin's pools apart.
    ///
    /// # Errors
    /// When there is no such table, or the pool is not one the engine can run.
    fn add_pool(&self, plugin: &str, table: &str, name: &str, json: &str) -> Result<(), Refused>;

    /// The stacks of one roll with the loot seed `seed` and no context, one line for
    /// each: the item, a tab, the count, a tab, the components as JSON.
    ///
    /// # Errors
    /// When there is no such table.
    fn roll(&self, table: &str, seed: i64) -> Result<alloc::string::String, Refused>;

    /// Drops every edit of `plugin`.
    fn forget(&self, plugin: &str);
}
