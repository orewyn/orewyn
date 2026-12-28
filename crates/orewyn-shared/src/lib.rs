//! What the instance and a plugin both compile: the chunk model, the AI engine of
//! mobs and the guest bindings. It is `no_std`, so a plugin that uses it has no WASI imports.
#![no_std]
#![deny(missing_docs)]

#[macro_use]
extern crate alloc;

pub mod ai;
#[allow(unsafe_code, reason = "generated bindings and the guest allocator")]
pub mod guest;
pub use orewyn_nbt::file as nbt;
pub mod schematic;
pub mod structure_file;
pub mod world;
