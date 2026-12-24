//! A native foundation that provides `test:greeter/api`, for the tests that
//! check a caller cannot tell it from the WebAssembly provider.

#![allow(dead_code, reason = "each test file uses some helpers")]

use std::sync::Arc;

use orewyn::plugin::contracts::generated::test_greeter_api::{self, GreeterApi};
use orewyn::plugin::contracts::{ContractError, Handle};
use orewyn::plugin::host::{Idle, NativeContext, NativeFoundation};
use orewyn::kernel::PluginInstance;

struct Greeter;

impl GreeterApi for Greeter {
    fn greet(&self, who: Handle, greeting: String) -> Result<String, ContractError> {
        Ok(format!("{greeting}, player {} (native)", who.slot))
    }

    fn count(&self) -> Result<u32, ContractError> {
        Ok(1)
    }
}

/// The foundation, with the given plugin ID.
pub struct NativeGreeter(pub &'static str);

impl NativeFoundation for NativeGreeter {
    fn manifest(&self) -> &'static str {
        match self.0 {
            "test:native-greeter" => {
                "id = \"test:native-greeter\"\nversion = \"1.0.0\"\nkind = \"foundation\"\n\
                 [provides]\n\"test:greeter/api\" = \"1.0.0\"\n"
            }
            _ => {
                "id = \"test:other\"\nversion = \"1.0.0\"\nkind = \"foundation\"\n\
                 [provides]\n\"test:engine-collision/api\" = \"1.0.0\"\n"
            }
        }
    }

    fn start(self: Box<Self>, ctx: &NativeContext) -> Result<Box<dyn PluginInstance>, String> {
        test_greeter_api::provide(&ctx.registry, ctx.plugin.as_str(), Arc::new(Greeter))
            .map_err(|e| e.to_string())?;
        Ok(Box::new(Idle))
    }
}
