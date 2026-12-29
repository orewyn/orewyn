//! Provides `example:greeting/greeter`.
#![no_std]
#![forbid(unsafe_code)]

use orewyn::prelude::*;

#[orewyn::plugin]
struct Provider {
    greeted: u32,
}

// The plugin needs a handlers block even when it handles no event.
#[orewyn::handlers]
impl Provider {}

#[orewyn::provides("example:greeting/greeter@1.0")]
impl Provider {
    /// The function of the contract. The signature is the WIT's: `result<string, string>`.
    fn greet(&mut self, name: String) -> Result<String, String> {
        self.greeted += 1;
        Ok(format!("Hello, {name}! ({} greeted)", self.greeted))
    }
}
