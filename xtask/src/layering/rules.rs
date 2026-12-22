//! The tables of the layering rules, kept apart from the code that checks them.

/// Crates that may depend on `loam-protocol`, directly or not.
pub(super) const PROTOCOL_USERS: [&str; 7] = [
    // NBT only, for the world formats.
    "loam-storage",
    "loam-protocol",
    "loam-edge",
    "loam-server",
    "loam-testclient",
    "loam-sdk-test",
    "xtask",
];

/// Crates that must not depend directly on each forbidden crate. `loam-bench`
/// reaches the protocol only through `loam-testclient`
/// ([ADR 0053](../../../docs/adr/0053-the-loam-bench-crate-layout.md)).
pub(super) const DIRECT_FORBIDDEN: [(&str, &[&str]); 2] = [
    (
        "loam-bench",
        &[
            "loam-protocol",
            "loam-edge",
            "loam-kernel",
            "loam-host",
            "loam-server",
        ],
    ),
    // The harness observes through the neutral methods of `loam-testclient`
    // ([ADR 0085](../../../docs/adr/0085-the-sdk-crate-layout-and-the-loam-crate-name.md)).
    ("loam-sdk-test", &["loam-protocol", "loam-edge"]),
];

/// The crates that a guest-side SDK crate must not reach.
const HOST_CRATES: [&str; 12] = [
    "loam-protocol",
    "loam-net",
    "loam-link",
    "loam-edge",
    "loam-config",
    "loam-server",
    "loam-model",
    "loam-kernel",
    "loam-plugin",
    "loam-host",
    "loam-contracts",
    "wasmtime",
];

/// Crates that must not reach each forbidden crate, through any chain of dependencies.
pub(super) const FORBIDDEN: [(&str, &[&str]); 14] = [
    // The vanilla providers are pure game logic. They serve the kernel, rewards and
    // commands, so they know none of them, and they never touch the network or a file
    // ([ADR 0222](../../../docs/adr/0222-fewer-crates.md)).
    (
        "loam-vanilla",
        &[
            "loam-protocol",
            "loam-net",
            "loam-edge",
            "loam-storage",
            "loam-kernel",
            "loam-plugin",
            "loam-host",
            "wasmtime",
        ],
    ),
    ("loam-sdk", &HOST_CRATES),
    // The kit is pure: it computes and never calls the host ([ADR 0113](../../../docs/adr/0113-the-loam-kit-crate.md)).
    ("loam-kit", &HOST_CRATES),
    ("loam-sdk-macros", &HOST_CRATES),
    ("cargo-loam", &["loam-protocol", "wasmtime"]),
    (
        "loam-bench",
        &["loam-edge", "loam-kernel", "loam-host", "loam-server"],
    ),
    ("loam-model", &["loam-protocol", "wasmtime"]),
    // The chunk model is neutral and has no I/O ([ADR 0111](../../../docs/adr/0105-the-chunk-model-and-its-crate.md)).
    ("loam-world", &["loam-protocol", "wasmtime"]),
    ("loam-kernel", &["loam-protocol", "loam-edge", "wasmtime"]),
    ("loam-plugin", &["loam-protocol", "wasmtime"]),
    ("loam-host", &["loam-protocol", "loam-edge"]),
    ("loam-contracts", &["loam-protocol"]),
    ("loam-config", &["loam-protocol", "wasmtime"]),
    ("loam-net", &["loam-edge"]),
];

/// A module and the sibling modules it may use.
pub(super) type ModuleRule = (&'static str, &'static [&'static str]);

/// The modules of a crate that were crates of their own, with the sibling modules each may
/// use. The compiler does not check a `use` between modules, so `cargo xtask check` does
/// ([ADR 0222](../../../docs/adr/0222-fewer-crates.md)).
pub(super) const MODULES: [(&str, &[ModuleRule]); 3] = [
    (
        "loam-vanilla",
        &[
            // The Java random sources, the block state registry and the tags.
            ("blocks", &["worldgen"]),
            ("light", &[]),
            // The Java random sources.
            ("loot", &["worldgen"]),
            ("physics", &[]),
            // Advancements and statistics are neutral data
            // ([ADR 0180](../../../docs/adr/0180-the-loam-progress-crate.md)).
            ("progress", &[]),
            // The redstone engine sits on its own host trait
            // ([ADR 0175](../../../docs/adr/0175-the-redstone-engine-is-a-crate-on-a-host-trait.md)).
            ("redstone", &[]),
            // The Java random sources and the biome temperature.
            ("rules", &["worldgen"]),
            ("worldgen", &[]),
        ],
    ),
    // The container formats do not know each other or the upgrader; the converter and the
    // whole-world storage at the root use all of them.
    ("loam-storage", &[("anvil", &[]), ("upgrade", &[])]),
    ("loam-net", &[("auth", &[])]),
];

/// Modules that only the listed files of their crate may use. The transport of `loam-net`
/// moves bytes and does not know who the player is.
pub(super) const PRIVATE_MODULES: [(&str, &str, &[&str]); 1] = [("loam-net", "auth", &["lib.rs"])];
