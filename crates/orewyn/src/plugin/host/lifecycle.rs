//! The `orewyn:lifecycle` hooks of a copy: save, restore and migrate, called
//! with typed values so that large state moves as bytes
//! ([ADR i1585](../../docs/adr/i1585-the-state-of-a-plugin-is-one-piece.md)).

/// The interface of the migration hook.
pub const MIGRATE: &str = "orewyn:lifecycle/migrate@0.1.0";

/// The interface of the state hooks.
pub const STATE: &str = "orewyn:lifecycle/state@0.1.0";
