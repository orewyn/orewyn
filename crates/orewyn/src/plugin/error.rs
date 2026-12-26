//! Errors, written for the admin who reads the log.

use crate::plugin::id::PluginId;

/// Why a manifest or a package was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ManifestError {
    /// The text is not valid TOML or has an unknown key.
    #[error("invalid manifest: {0}")]
    Toml(String),
    /// The plugin ID is not `namespace:name`.
    #[error("invalid plugin ID {0:?}: use lowercase `namespace:name`, nest the name with `/`")]
    BadId(String),
    /// A version or a version requirement does not parse.
    #[error("{plugin}: invalid version {value:?} for `{key}`: {reason}")]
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
    #[error("{plugin}: {reason}")]
    Unsupported {
        /// The plugin.
        plugin: String,
        /// What is not supported and when it comes.
        reason: String,
    },
    /// The manifest contradicts itself or the platform.
    #[error("{plugin}: {reason}")]
    Invalid {
        /// The plugin.
        plugin: String,
        /// What is wrong.
        reason: String,
    },
    /// The WebAssembly file could not be read.
    #[error("not a WebAssembly file: {0}")]
    Wasm(String),
    /// A package has no `orewyn:manifest` section.
    #[error("the package has no `orewyn:manifest` custom section")]
    NoSection,
    /// The same plugin ID is in two manifests.
    #[error("plugin {0} is declared twice")]
    Duplicate(PluginId),
}

/// Why the plugins cannot start together.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum GraphError {
    /// Two plugins add a command with one name.
    #[error("{first} and {second} both add the command `{command}`")]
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
        "{first} and {second} both declare the permission `{permission}`; one plugin holds a name, so disable one of them"
    )]
    PermissionConflict {
        /// The name.
        permission: String,
        /// The first plugin in ID order.
        first: PluginId,
        /// The other.
        second: PluginId,
    },
    /// Two plugins define the same event.
    #[error("{first} and {second} both define the event {event}; disable one of them")]
    EventConflict {
        /// The event.
        event: String,
        /// The first plugin in ID order.
        first: PluginId,
        /// The other.
        second: PluginId,
    },
    /// A plugin requires a contract that no plugin provides.
    #[error("{plugin} requires the contract {contract}, but no plugin provides it")]
    Missing {
        /// The plugin that asks.
        plugin: PluginId,
        /// The contract.
        contract: String,
    },
    /// A provider exists, but not at a version that the plugin accepts.
    #[error("{plugin} requires {contract} {wanted}, but {found}")]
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
    #[error("{contract} is exclusive, but {first} and {second} both provide it; disable one")]
    TwoProviders {
        /// The contract.
        contract: String,
        /// One provider.
        first: PluginId,
        /// The other.
        second: PluginId,
    },
    /// A plugin provides or requires a contract that no WIT file defines.
    #[error("{plugin} names the contract {contract}, which no WIT file in wit/ defines")]
    UnknownContract {
        /// The plugin.
        plugin: PluginId,
        /// The contract.
        contract: String,
    },
    /// Two plugins define the same component.
    #[error("{first} and {second} both define the component {component}; disable one of them")]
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
        "{first} and {second} both claim the {hook} of {block}; one plugin holds a pair, so disable one of them"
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
    /// A query names a component that no enabled plugin defines.
    #[error("{plugin} uses the component {component}, which no enabled plugin defines")]
    UnknownComponent {
        /// The plugin.
        plugin: PluginId,
        /// The component.
        component: String,
    },
}
