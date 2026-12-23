//! What the macro read from `orewyn.toml` for a plugin.

/// The parts of the manifest that the plugin's code reports to the host at
/// `init`: the host compares them with the manifest and refuses a plugin
/// whose code uses more than its manifest declares. `#[orewyn::plugin]`
/// writes this impl from `orewyn.toml`.
pub trait Declared {
    /// The components that the queries of the manifest read.
    const READS: &'static [&'static str];
    /// The contracts that the manifest requires or lists as optional.
    const CONTRACTS: &'static [&'static str];
}
