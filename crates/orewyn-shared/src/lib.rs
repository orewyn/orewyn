//! What the instance and a plugin both compile: the chunk model and the guest
//! bindings. It is `no_std`, so a plugin that uses it has no WASI imports.
#![no_std]
#![deny(missing_docs)]

#[macro_use]
extern crate alloc;

#[allow(unsafe_code, reason = "generated bindings and the guest allocator")]
pub mod guest;
pub mod world;
