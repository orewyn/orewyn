//! Errors, written for the admin who reads the log.

use crate::plugin::id::PluginId;
use crate::plugin::visible::visible;

/// Why a manifest or a package was refused.
///
/// Every string that a manifest can choose is shown through `visible`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ManifestError {
    /// The text is not valid TOML or has an unknown key.
    #[error("invalid manifest: {}", visible(.0))]
    Toml(String),
    /// The plugin ID is not `namespace:name`.
    #[error("invalid plugin ID {0:?}: use lowercase `namespace:name`, nest the name with `/`")]
    BadId(String),
    /// A version or a version requirement does not parse.
    #[error(
        "{}: invalid version {value:?} for `{}`: {}",
        visible(.plugin),
        visible(.key),
        visible(.reason)
    )]
    BadVersion {
        /// The plugin.
        plugin: String,
        /// The key.
        key: String,
        /// The value.
        value: String,
        /// Why.
        reason: String,
    },
    /// The manifest asks for something 0.0.2 does not run.
    #[error("{}: {}", visible(.plugin), visible(.reason))]
    Unsupported {
        /// The plugin.
        plugin: String,
        /// What is not supported and when it comes.
        reason: String,
    },
    /// The manifest contradicts itself or the platform.
    #[error("{}: {}", visible(.plugin), visible(.reason))]
    Invalid {
        /// The plugin.
        plugin: String,
        /// What is wrong.
        reason: String,
    },
    /// The WebAssembly file could not be read.
    #[error("not a WebAssembly file: {}", visible(.0))]
    Wasm(String),
    /// The `orewyn:data` section cannot be read.
    #[error("the `orewyn:data` section: {}", visible(.0))]
    Data(String),
    /// A package has no `orewyn:manifest` section.
    #[error("the package has no `orewyn:manifest` custom section")]
    NoSection,
    /// The same plugin ID is in two manifests.
    #[error("plugin {0} is declared twice")]
    Duplicate(PluginId),
}

/// Why the plugins cannot start together.
///
/// Every string that a manifest can choose is shown through `visible`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum GraphError {
    /// Two plugins add the same registry entry.
    #[error("{first} and {second} both add the registry entry of `{}`", visible(.file))]
    EntryConflict {
        /// The path of the entry.
        file: String,
        /// The first plugin in ID order.
        first: PluginId,
        /// The second.
        second: PluginId,
    },
    /// Two plugins add a command with one name.
    #[error("{first} and {second} both add the command `{}`", visible(.command))]
    CommandConflict {
        /// The name.
        command: String,
        /// The first plugin in ID order.
        first: PluginId,
        /// The other.
        second: PluginId,
    },
    /// Two plugins declare one named permission, or one declares the name that a command of
    /// the other generates.
    #[error(
        "{first} and {second} both declare the permission `{}`; one plugin holds a name, so disable one of them",
        visible(.permission)
    )]
    PermissionConflict {
        /// The name.
        permission: String,
        /// The first plugin in ID order.
        first: PluginId,
        /// The other.
        second: PluginId,
    },
    /// The permission expressions of two plugins start with the same fixed text.
    #[error(
        "the permission expression `{}` of {first} and `{}` of {second} start with the same fixed text; disable one of them",
        visible(.first_pattern),
        visible(.second_pattern)
    )]
    PatternConflict {
        /// The first plugin in ID order.
        first: PluginId,
        /// Its expression.
        first_pattern: String,
        /// The other.
        second: PluginId,
        /// Its expression.
        second_pattern: String,
    },
    /// A permission expression of one plugin matches a name of another.
    #[error(
        "the permission expression `{}` of {plugin} matches `{}` of {holder}; disable one of them",
        visible(.pattern),
        visible(.permission)
    )]
    PatternTakesName {
        /// The plugin with the expression.
        plugin: PluginId,
        /// The expression.
        pattern: String,
        /// The name.
        permission: String,
        /// The plugin that declares the name.
        holder: PluginId,
    },
    /// Two plugins define the same event.
    #[error("{first} and {second} both define the event {}; remove one of them", visible(.event))]
    EventConflict {
        /// The event.
        event: String,
        /// The first plugin in ID order.
        first: PluginId,
        /// The other.
        second: PluginId,
    },
    /// A plugin requires a contract that no plugin provides.
    #[error("{plugin} requires the contract {}, but no plugin provides it", visible(.contract))]
    Missing {
        /// The plugin that asks.
        plugin: PluginId,
        /// The contract.
        contract: String,
    },
    /// A provider exists, but not at a version that the plugin accepts.
    #[error(
        "{plugin} requires {} {}, but {}",
        visible(.contract),
        visible(.wanted),
        visible(.found)
    )]
    VersionConflict {
        /// The plugin that asks.
        plugin: PluginId,
        /// The contract.
        contract: String,
        /// The accepted versions.
        wanted: String,
        /// What the providers offer.
        found: String,
    },
    /// Plugins wait on each other.
    #[error("plugins depend on each other in a cycle: {}", .0.iter().map(PluginId::as_str).collect::<Vec<_>>().join(" -> "))]
    Cycle(Vec<PluginId>),
    /// Two plugins provide an exclusive contract.
    #[error(
        "{} is exclusive, but {first} and {second} both provide it; disable one",
        visible(.contract)
    )]
    TwoProviders {
        /// The contract.
        contract: String,
        /// One provider.
        first: PluginId,
        /// The other.
        second: PluginId,
    },
    /// A plugin provides or requires a contract that no WIT file defines.
    #[error(
        "{plugin} names the contract {}, which no WIT file in wit/ defines",
        visible(.contract)
    )]
    UnknownContract {
        /// The plugin.
        plugin: PluginId,
        /// The contract.
        contract: String,
    },
    /// Two plugins define the same component.
    #[error(
        "{first} and {second} both define the component {}; disable one of them",
        visible(.component)
    )]
    ComponentConflict {
        /// The component.
        component: String,
        /// One plugin.
        first: PluginId,
        /// The other.
        second: PluginId,
    },
    /// Two plugins claim the same hook of a block.
    #[error(
        "{first} and {second} both claim the {hook} of {}; one plugin holds a pair, so disable one of them",
        visible(.block)
    )]
    BlockConflict {
        /// The block.
        block: String,
        /// The hook.
        hook: crate::plugin::manifest::BlockHook,
        /// One plugin.
        first: PluginId,
        /// The other.
        second: PluginId,
    },
    /// Two plugins claim what one plugin holds.
    #[error(
        "{first} and {second} both claim the {claim}; one plugin holds them, so disable one of them"
    )]
    SoleConflict {
        /// What both claim.
        claim: &'static str,
        /// One plugin.
        first: PluginId,
        /// The other.
        second: PluginId,
    },
    /// A query names a component that no enabled plugin defines.
    #[error(
        "{plugin} uses the component {}, which no enabled plugin defines",
        visible(.component)
    )]
    UnknownComponent {
        /// The plugin.
        plugin: PluginId,
        /// The component.
        component: String,
    },
}
