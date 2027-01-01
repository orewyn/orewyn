//! The crates that came out of `orewyn`.

use super::ModuleRule;

/// A crate that came out of `orewyn`, and the other crates of the workspace it
/// may depend on. The compiler holds the rest: a crate can name only those
/// ([ADR-0693](../../../../docs/adr/ADR-0693-a-crate-for-each-concern.md)).
pub(in crate::layering) const CRATES: &[ModuleRule] = &[
    // Its tests name the crate itself, to use its public API.
    (
        "orewyn-anvil",
        &[
            "orewyn-anvil",
            "orewyn-behaviour",
            "orewyn-datapack",
            "orewyn-model",
            "orewyn-shared",
            "orewyn-storage",
        ],
    ),
    (
        "orewyn-behaviour",
        &[
            "orewyn-datapack",
            "orewyn-model",
            "orewyn-random",
            "orewyn-shared",
        ],
    ),
    ("orewyn-config", &["orewyn-model", "orewyn-shared"]),
    // Its tests name the crate itself, to turn on the contracts.
    (
        "orewyn-contracts",
        &[
            "orewyn-contracts",
            "orewyn-model",
            "orewyn-shared",
            "orewyn-witgen",
        ],
    ),
    (
        "orewyn-edge",
        &[
            "orewyn-model",
            "orewyn-net",
            "orewyn-protocol",
            "orewyn-shared",
            "orewyn-telemetry",
        ],
    ),
    // Its tests name the crate itself, to use its public API.
    (
        "orewyn-database",
        &[
            "orewyn-config",
            "orewyn-contracts",
            "orewyn-database",
            "orewyn-model",
            "orewyn-shared",
            "orewyn-storage",
            "orewyn-telemetry",
        ],
    ),
    ("orewyn-datapack", &[]),
    ("orewyn-extract", &["orewyn-anvil", "orewyn-model"]),
    // Its tests name the crate itself, to use its public API.
    (
        "orewyn-registry",
        &["orewyn-registry", "orewyn-model", "orewyn-storage"],
    ),
    // Its tests name the crate itself, to use its public API.
    (
        "orewyn-kernel",
        &[
            "orewyn-contracts",
            "orewyn-datapack",
            "orewyn-kernel",
            "orewyn-model",
            "orewyn-random",
            "orewyn-shared",
            "orewyn-telemetry",
        ],
    ),
    // Its tests name the crate itself, to use its public API.
    (
        "orewyn-linear",
        &["orewyn-linear", "orewyn-model", "orewyn-storage"],
    ),
    (
        "orewyn-model",
        &[
            "orewyn-nbt",
            "orewyn-shared",
            "orewyn-telemetry",
            "orewyn-codegen",
        ],
    ),
    ("orewyn-nbt", &[]),
    // Its tests name the crate itself, to turn on the link.
    (
        "orewyn-net",
        &[
            "orewyn-model",
            "orewyn-net",
            "orewyn-random",
            "orewyn-telemetry",
        ],
    ),
    // Its tests name the crate itself, to turn on the `Arbitrary` packets.
    (
        "orewyn-protocol",
        &["orewyn-model", "orewyn-protocol", "orewyn-codegen"],
    ),
    (
        "orewyn-schematic",
        &["orewyn-anvil", "orewyn-model", "orewyn-shared"],
    ),
    // Its tests name the crate itself, to use its public API.
    (
        "orewyn-slime",
        &[
            "orewyn-anvil",
            "orewyn-model",
            "orewyn-shared",
            "orewyn-slime",
            "orewyn-storage",
        ],
    ),
    ("orewyn-random", &[]),
    ("orewyn-storage", &["orewyn-model", "orewyn-shared"]),
    // Its tests name the crate itself and the storages that they run it on.
    (
        "orewyn-storage-conformance",
        &[
            "orewyn-anvil",
            "orewyn-linear",
            "orewyn-model",
            "orewyn-polar",
            "orewyn-shared",
            "orewyn-slime",
            "orewyn-storage",
            "orewyn-storage-conformance",
        ],
    ),
    (
        "orewyn-polar",
        &["orewyn-model", "orewyn-shared", "orewyn-storage"],
    ),
    // Its tests name the crate itself, to use its public API.
    ("orewyn-prepared", &["orewyn-prepared", "orewyn-storage"]),
    // The plugin host, the only crate that uses Wasmtime
    // ([ADR-0023](../../../docs/adr/ADR-0023-wasmtime-version.md)).
    (
        "orewyn-host",
        &[
            "orewyn-config",
            "orewyn-contracts",
            "orewyn-database",
            "orewyn-datapack",
            "orewyn-kernel",
            "orewyn-model",
            "orewyn-registry",
            "orewyn-shared",
            "orewyn-storage",
            "orewyn-telemetry",
        ],
    ),
    ("orewyn-telemetry", &[]),
    ("orewyn-witgen", &[]),
    ("orewyn-codegen", &[]),
    (
        "orewyn-testclient",
        &[
            "orewyn-model",
            "orewyn-net",
            "orewyn-protocol",
            "orewyn-shared",
        ],
    ),
];

/// A crate whose modules have rules of their own in [`MODULES`]: its source
/// folder, and the module that `orewyn` re-exports it as.
pub(in crate::layering) const SPLIT: [(&str, &str); 3] = [
    ("crates/orewyn-host/src", "plugin::host"),
    ("crates/orewyn-kernel/src", "kernel"),
    ("crates/orewyn-net/src", "net"),
];
