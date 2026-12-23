//! Contracts: typed calls to the plugins that provide them.
//!
//! A contract is a WIT interface. `orewyn::contract!("example:greeter/api@1.0")`
//! makes the module of its functions, after it has checked that the
//! manifest requires or lists it as optional. Every function returns a
//! `Result`: the provider can be disabled, can trap, or can refuse.
//!
//! ```ignore
//! orewyn::contract!("example:greeter/api@1.0");
//!
//! fn greet() -> Result<String, Error> {
//!     contracts::call(api::greet("hello"))
//! }
//! ```
//!
//! That example is `ignore`d because a contract exists only in a plugin
//! that has its WIT (the `contract` template shows it running). What the
//! SDK adds to a generated call is [`call`]: the error becomes an [`Error`](crate::Error).
//!
//! ```
//! use orewyn::prelude::*;
//!
//! let failed: Result<u32, String> = Err("the provider is disabled".to_string());
//! let err = orewyn::contracts::call(failed).unwrap_err();
//! assert_eq!(err.message(), "the provider is disabled");
//! assert_eq!(orewyn::contracts::call(Ok::<_, String>(7)), Ok(7));
//! ```

use alloc::string::String;

use crate::error::Error;

/// Turns the `Result<T, String>` of a generated call into a `Result<T, Error>`.
///
/// # Errors
///
/// The error of the call.
pub fn call<T>(result: Result<T, String>) -> Result<T, Error> {
    result.map_err(Error::from)
}
