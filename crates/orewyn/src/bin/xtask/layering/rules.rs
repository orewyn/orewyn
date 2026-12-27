//! The tables of the layering rules, kept apart from the code that checks them.

/// A crate that came out of `orewyn`, and the other crates of the workspace it
/// may depend on. The compiler holds the rest: a crate can name only those
/// ([ADR-0693](../../../docs/adr/ADR-0693-a-crate-for-each-concern.md)).
pub(super) const CRATES: &[ModuleRule] = &[
    // Its tests name the crate itself, to use its public API.
    (
        "orewyn-anvil",
        &[
            "orewyn-anvil",
            "orewyn-behaviour",
            "orewyn-model",
            "orewyn-shared",
            "orewyn-storage",
        ],
    ),
    ("orewyn-behaviour", &["orewyn-model", "orewyn-shared"]),
    ("orewyn-config", &["orewyn-model", "orewyn-shared"]),
    // Its tests name the crate itself, to turn on the contracts.
    (
        "orewyn-contracts",
        &["orewyn-contracts", "orewyn-model", "orewyn-shared"],
    ),
    ("orewyn-model", &["orewyn-shared", "orewyn-telemetry"]),
    // Its tests name the crate itself, to turn on the link.
    (
        "orewyn-net",
        &["orewyn-model", "orewyn-net", "orewyn-telemetry"],
    ),
    // Its tests name the crate itself, to turn on the `Arbitrary` packets.
    ("orewyn-protocol", &["orewyn-model", "orewyn-protocol"]),
    ("orewyn-storage", &["orewyn-model", "orewyn-shared"]),
    (
        "orewyn-polar",
        &["orewyn-model", "orewyn-shared", "orewyn-storage"],
    ),
    ("orewyn-telemetry", &[]),
    (
        "orewyn-testclient",
        &["orewyn-net", "orewyn-protocol", "orewyn-shared"],
    ),
];

/// A crate whose modules have rules of their own in [`MODULES`]: its source
/// folder, and the module that `orewyn` re-exports it as.
pub(super) const SPLIT: [(&str, &str); 1] = [("crates/orewyn-net/src", "net")];

/// A module of `orewyn` and the other modules it may use. A module that became a
/// crate keeps its row: `orewyn` re-exports it under the same path.
pub(super) type ModuleRule = (&'static str, &'static [&'static str]);

/// Every module that has a direction of its own. A file belongs to the longest
/// path here that it sits under, and may name under `crate::` its own module and
/// those listed for it. The compiler does not check a `use` between modules, so
/// `cargo xtask check` does
/// ([ADR-0312](../../../docs/adr/ADR-0312-four-crates.md)).
///
/// Only `edge` and `tools::testclient` know Java packet types. `storage` shares
/// NBT with them through `wire`
/// ([ADR-0005](../../../docs/adr/ADR-0005-one-protocol-variant-behind-the-edge.md)).
pub(super) const MODULES: [ModuleRule; 42] = [
    ("config", &["secret", "toml_error"]),
    (
        "edge",
        &[
            "model",
            "net",
            "net::auth",
            "protocol",
            "telemetry",
            "version",
        ],
    ),
    // Which extraction wrote the vanilla data: everything that reads it asks here
    // ([ADR-0411](../../../docs/adr/ADR-0411-stale-vanilla-data-is-refused.md)).
    ("extraction", &[]),
    // The flat world of the core
    // ([ADR-0556](../../../docs/adr/ADR-0556-the-core-has-a-flat-generator.md)).
    ("flat", &[]),
    (
        "instance",
        &[
            "config",
            "edge",
            "extraction",
            "flat",
            "kernel",
            "model",
            "net",
            "net::auth",
            "net::link",
            "plugin",
            "plugin::host",
            "storage",
            "storage::anvil",
            "storage::file",
            "storage::upgrade",
            "telemetry",
            "version",
            "vanilla",
            "vanilla::loot",
            "vanilla::mobs",
            "vanilla::blocks",
            "vanilla::light",
            "vanilla::physics",
            "vanilla::progress",
            "vanilla::redstone",
            "vanilla::rules",
            "vanilla::spawning",
            "vanilla::worldgen",
        ],
    ),
    (
        "kernel",
        &[
            "extraction",
            "model",
            "plugin",
            "plugin::contracts",
            "telemetry",
        ],
    ),
    // The compound of an item stack, which a dialog and a world file both hold.
    ("model", &["telemetry", "wire"]),
    // The transport moves bytes and does not know who the player is.
    ("net", &[]),
    ("net::auth", &["secret", "telemetry"]),
    // The link knows no message meaning; from the transport it takes the places
    // of a listener
    // ([ADR-0145](../../../docs/adr/ADR-0145-the-link-crate.md)).
    ("net::link", &["net"]),
    ("plugin", &["model", "toml_error"]),
    ("plugin::contracts", &[]),
    (
        "plugin::host",
        &[
            "config",
            "extraction",
            "kernel",
            "model",
            "plugin",
            "plugin::contracts",
            "storage::file",
            "telemetry",
            "version",
        ],
    ),
    ("protocol", &["version", "wire"]),
    // How a TOML file that does not parse is told: the config and the manifests share it.
    ("toml_error", &[]),
    // The converter and the whole-world storage use every container format; the
    // formats and the upgrader do not know each other.
    (
        "storage",
        &[
            "model",
            "wire",
            "storage::anvil",
            "storage::file",
            "storage::json",
            "storage::upgrade",
            "storage::zstd",
            "version",
        ],
    ),
    // Anvil is a crate; this module adds Linear to what it re-exports.
    ("storage::anvil", &["storage::linear"]),
    // Linear writes its files whole and compresses them with zstd, as the formats at
    // the root of `storage` do.
    ("storage::linear", &["storage::file", "storage::zstd"]),
    // Text that `Debug` never shows.
    ("secret", &[]),
    ("storage::file", &[]),
    ("storage::json", &["wire", "storage::upgrade"]),
    ("storage::upgrade", &["model", "wire", "storage::json"]),
    ("storage::zstd", &[]),
    // Names and instruments: whoever measures may use them.
    ("telemetry", &[]),
    // The benchmark tool and the harness observe through the neutral methods of
    // the test client ([ADR-0046](../../../docs/adr/ADR-0046-the-orewyn-bench-crate-layout.md)).
    (
        "tools::bench",
        &["model", "plugin", "storage::anvil", "tools::testclient"],
    ),
    (
        "tools::harness",
        &[
            "config",
            "instance",
            "kernel",
            "model",
            "net",
            "net::auth",
            "plugin",
            "tools::testclient",
        ],
    ),
    ("tools::testclient", &["net", "net::auth", "protocol"]),
    ("tools::witgen", &[]),
    ("version", &[]),
    // The vanilla providers are pure game logic: no packet, socket, file, kernel
    // or plugin ([ADR-0312](../../../docs/adr/ADR-0312-four-crates.md)).
    ("vanilla", &[]),
    // The Java random sources, the block state registry and the tags.
    (
        "vanilla::blocks",
        &[
            "vanilla::light",
            "vanilla::physics",
            "vanilla::rules",
            "vanilla::worldgen",
        ],
    ),
    ("vanilla::light", &["model"]),
    ("vanilla::loot", &["extraction", "vanilla::worldgen"]),
    ("vanilla::mobs", &["vanilla::mobs::behaviour"]),
    // The behaviours name no mob.
    ("vanilla::mobs::behaviour", &[]),
    ("vanilla::physics", &[]),
    ("vanilla::progress", &["extraction"]),
    ("vanilla::redstone", &[]),
    ("vanilla::rules", &["vanilla::worldgen"]),
    ("vanilla::spawning", &["vanilla::worldgen", "wire"]),
    ("vanilla::worldgen", &["extraction"]),
    ("wire", &[]),
];

/// An external crate that only these modules may name.
pub(super) const ONLY_IN: [(&str, &[&str]); 1] = [("wasmtime", &["plugin::host"])];

/// Calls that the listed modules may not make, because a tick must give the same
/// output every time it is replayed
/// ([ADR-0052](../../../docs/adr/ADR-0052-the-replay-boundary-at-the-kernels-input.md)).
/// A call under `#[allow(clippy::disallowed_methods, ..)]` is the sanctioned one.
pub(super) const DETERMINISTIC: [&str; 2] = ["kernel", "plugin::host"];

/// What breaks a replay.
pub(super) const NONDETERMINISTIC: [&str; 5] = [
    "Instant::now(",
    "SystemTime::now(",
    "RandomState::new(",
    "thread::spawn(",
    "thread::Builder::new(",
];
