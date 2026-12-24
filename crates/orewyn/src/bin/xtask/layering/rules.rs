//! The tables of the layering rules, kept apart from the code that checks them.

/// Crates that may depend on `orewyn-protocol`, directly or not.
pub(super) const PROTOCOL_USERS: [&str; 7] = [
    // NBT only, for the world formats.
    "orewyn-storage",
    "orewyn-protocol",
    "orewyn-edge",
    "orewyn",
    "orewyn-testclient",
    "orewyn-sdk-test",
    "xtask",
];

/// Crates that must not depend directly on each forbidden crate. `orewyn-bench`
/// reaches the protocol only through `orewyn-testclient`
/// ([ADR 0053](../../../docs/adr/0053-the-orewyn-bench-crate-layout.md)).
pub(super) const DIRECT_FORBIDDEN: [(&str, &[&str]); 2] = [
    (
        "orewyn-bench",
        &[
            "orewyn-protocol",
            "orewyn-edge",
            "orewyn-kernel",
            "orewyn-host",
            "orewyn",
        ],
    ),
    // The harness observes through the neutral methods of `orewyn-testclient`
    // ([ADR 0085](../../../docs/adr/0085-the-sdk-crate-layout-and-the-orewyn-crate-name.md)).
    ("orewyn-sdk-test", &["orewyn-protocol", "orewyn-edge"]),
];

/// The crates that a guest-side SDK crate must not reach.
const HOST_CRATES: [&str; 12] = [
    "orewyn-protocol",
    "orewyn-net",
    "orewyn-link",
    "orewyn-edge",
    "orewyn-config",
    "orewyn",
    "orewyn-model",
    "orewyn-kernel",
    "orewyn-plugin",
    "orewyn-host",
    "orewyn-contracts",
    "wasmtime",
];

/// Crates that must not reach each forbidden crate, through any chain of dependencies.
pub(super) const FORBIDDEN: [(&str, &[&str]); 13] = [
    // The vanilla providers are pure game logic. They serve the kernel, rewards and
    // commands, so they know none of them, and they never touch the network or a file
    // ([ADR 0222](../../../docs/adr/0222-fewer-crates.md)).
    (
        "orewyn-vanilla",
        &[
            "orewyn-protocol",
            "orewyn-net",
            "orewyn-edge",
            "orewyn-storage",
            "orewyn-kernel",
            "orewyn-plugin",
            "orewyn-host",
            "wasmtime",
        ],
    ),
    ("orewyn-sdk", &HOST_CRATES),
    ("orewyn-sdk-macros", &HOST_CRATES),
    ("cargo-orewyn", &["orewyn-protocol", "wasmtime"]),
    (
        "orewyn-bench",
        &["orewyn-edge", "orewyn-kernel", "orewyn-host", "orewyn"],
    ),
    ("orewyn-model", &["orewyn-protocol", "wasmtime"]),
    // The chunk model is neutral and has no I/O ([ADR 0111](../../../docs/adr/0105-the-chunk-model-and-its-crate.md)).
    ("orewyn-world", &["orewyn-protocol", "wasmtime"]),
    (
        "orewyn-kernel",
        &["orewyn-protocol", "orewyn-edge", "wasmtime"],
    ),
    ("orewyn-plugin", &["orewyn-protocol", "wasmtime"]),
    ("orewyn-host", &["orewyn-protocol", "orewyn-edge"]),
    ("orewyn-contracts", &["orewyn-protocol"]),
    ("orewyn-config", &["orewyn-protocol", "wasmtime"]),
    ("orewyn-net", &["orewyn-edge"]),
];

/// A module and the sibling modules it may use.
pub(super) type ModuleRule = (&'static str, &'static [&'static str]);

/// The modules of a crate that were crates of their own, with the sibling modules each may
/// use. The compiler does not check a `use` between modules, so `cargo xtask check` does
/// ([ADR 0222](../../../docs/adr/0222-fewer-crates.md)).
pub(super) const MODULES: [(&str, &[ModuleRule]); 3] = [
    (
        "orewyn-vanilla",
        &[
            // The Java random sources, the block state registry and the tags; the light
            // properties of a state for growth, and its collision boxes for fluids.
            ("blocks", &["light", "physics", "worldgen"]),
            ("light", &[]),
            // The Java random sources.
            ("loot", &["worldgen"]),
            ("physics", &[]),
            // Advancements and statistics are neutral data
            // ([ADR 0180](../../../docs/adr/0180-the-orewyn-progress-crate.md)).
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
    // whole-world storage at the root use all of them. Linear, in `anvil`, writes its
    // files whole and compresses them with zstd, as the root's formats do. Both may use
    // the JSON to NBT conversion.
    (
        "orewyn-storage",
        &[("anvil", &["file", "json", "zstd"]), ("upgrade", &["json"])],
    ),
    ("orewyn-net", &[("auth", &[])]),
];

/// Modules that only the listed files of their crate may use. The transport of `orewyn-net`
/// moves bytes and does not know who the player is.
pub(super) const PRIVATE_MODULES: [(&str, &str, &[&str]); 1] =
    [("orewyn-net", "auth", &["lib.rs"])];
