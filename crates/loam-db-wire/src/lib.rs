//! The bytes of `host:database`: what a plugin asks and what it gets back.
//! The SDK encodes a [`Request`] in the guest, the host decodes it; a
//! [`Reply`] travels the other way.

#![no_std]

extern crate alloc;

mod codec;
mod types;

pub use codec::{Wire, decode, encode};
pub use types::{Migration, Output, Reply, Request, Sql, Statement, Value};
