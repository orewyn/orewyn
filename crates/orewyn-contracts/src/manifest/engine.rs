//! The engine contracts: the contracts that the core defines and calls.

/// Each is marked `orewyn:contract engine` in its WIT; a test in `orewyn-host`
/// checks that this list and the marks agree.
pub const ENGINE_CONTRACTS: &[&str] = &[
    "orewyn:world-gen/api",
    "orewyn:world-gen/structures",
    "orewyn:world-gen/tiles",
    "orewyn:mobs/api",
    "test:engine-motion/api",
    "test:engine-collision/api",
    "test:greeter/api",
];
