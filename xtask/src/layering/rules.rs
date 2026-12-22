//! The tables of the layering rules, kept apart from the code that checks them.

/// Crates that may depend on `loam-protocol`, directly or not.
pub(super) const PROTOCOL_USERS: [&str; 9] = [
    "loam-anvil",
    // NBT only, for the world formats.
    "loam-storage",
    // NBT only.
    "loam-upgrade",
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
const HOST_CRATES: [&str; 13] = [
    "loam-protocol",
    "loam-net",
    "loam-link",
    "loam-auth",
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
pub(super) const FORBIDDEN: [(&str, &[&str]); 19] = [
    // The loot engine serves the kernel, rewards and commands, so it knows none of
    // them ([ADR 0170](../../../docs/adr/0170-the-loot-crate-and-its-item-stack.md)).
    (
        "loam-loot",
        &[
            "loam-protocol",
            "loam-edge",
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
    // Advancements and statistics are neutral data ([ADR 0180](../../../docs/adr/0180-the-loam-progress-crate.md)).
    (
        "loam-progress",
        &[
            "loam-protocol",
            "loam-edge",
            "loam-kernel",
            "loam-host",
            "wasmtime",
        ],
    ),
    ("loam-plugin", &["loam-protocol", "wasmtime"]),
    ("loam-host", &["loam-protocol", "loam-edge"]),
    ("loam-contracts", &["loam-protocol"]),
    ("loam-config", &["loam-protocol", "wasmtime"]),
    // World rules are pure state and decisions ([ADR 0185](../../../docs/adr/0185-the-world-rules-crate.md)).
    (
        "loam-rules",
        &["loam-protocol", "loam-edge", "loam-kernel", "wasmtime"],
    ),
    ("loam-net", &["loam-edge", "loam-auth"]),
    ("loam-auth", &["loam-edge"]),
    (
        "loam-vanilla-gen",
        &["loam-protocol", "loam-edge", "loam-kernel", "wasmtime"],
    ),
    // The redstone engine sits on its own host trait, not on the kernel
    // ([ADR 0175](../../../docs/adr/0175-the-redstone-engine-is-a-crate-on-a-host-trait.md)).
    (
        "loam-redstone",
        &[
            "loam-protocol",
            "loam-edge",
            "loam-kernel",
            "loam-host",
            "loam-plugin",
            "wasmtime",
        ],
    ),
];
