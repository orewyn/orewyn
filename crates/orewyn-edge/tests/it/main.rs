//! The integration tests of `orewyn-edge`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).

mod component_limits;
mod component_predicates;
mod components;
mod forwarding;
mod forwarding_vectors;
