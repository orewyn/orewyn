//! The integration tests of `orewyn-protocol`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).

mod primitives;
mod roundtrip_packets;
mod wire_shapes;
