//! What names a plugin.

/// A plugin: a type that the host makes once for each copy.
///
/// ```
/// use orewyn::prelude::*;
///
/// #[derive(Default)]
/// struct Quiet;
///
/// impl Plugin for Quiet {
///     const ID: &'static str = "acme:quiet";
/// }
/// impl Handlers for Quiet {}
/// impl orewyn::plugin::StationHandlers for Quiet {}
/// impl orewyn::plugin::AskHandlers for Quiet {}
/// impl orewyn::plugin::CompostHandlers for Quiet {}
/// impl orewyn::plugin::StrikeHandlers for Quiet {}
/// impl orewyn::plugin::BlockHandlers for Quiet {}
/// impl StateHooks for Quiet {}
/// assert_eq!(Quiet::ID, "acme:quiet");
/// ```
pub trait Plugin: Default + 'static {
    /// The plugin ID, the `id` of its `[[plugin]]` table in `orewyn.toml`.
    const ID: &'static str;
}
