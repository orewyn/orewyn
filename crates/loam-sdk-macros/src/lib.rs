//! Preview: this API changes before 0.7.3.
//!
//! The attribute macros of the Loam SDK. Use them through the `loam` crate:
//!
//! - `#[loam::plugin]` on a struct makes it a plugin of `loam.toml`.
//! - `#[loam::handlers]` on an impl block finds the handler methods
//!   (`#[loam::on("event")]`, `#[loam::react("event")]`,
//!   `#[loam::on_world("event")]`, `#[loam::tick]`, `#[loam::message]`, `#[loam::database]`,
//!   `#[loam::start]` and the hooks `#[loam::save]`, `#[loam::restore]`,
//!   `#[loam::merge_out]`, `#[loam::merge_in]`, `#[loam::split_out]`,
//!   `#[loam::split_in]`).
//! - `#[loam::provides("vendor:pkg/iface@1.0")]` on an impl block exports a contract.
//! - `loam::contract!("vendor:pkg/iface@1.0")` imports the calls of a contract.
//!
//! Each macro reads `loam.toml` at compile time and fails the build, with
//! the file and the line, when the manifest does not parse, a handler is for
//! an event that the plugin does not subscribe to, or the code uses a
//! contract that the manifest does not declare.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

use proc_macro::TokenStream;

mod contract;
mod handlers;
mod manifest;
mod plugin;
mod provides;

fn done(result: syn::Result<proc_macro2::TokenStream>) -> TokenStream {
    result.unwrap_or_else(syn::Error::into_compile_error).into()
}

/// Marks a struct as a plugin of `loam.toml`. The plugin needs `Default`; the
/// macro derives it when the struct does not.
///
/// Takes `id = "vendor:name"` when `loam.toml` has more than one `[[plugin]]`.
#[proc_macro_attribute]
pub fn plugin(args: TokenStream, item: TokenStream) -> TokenStream {
    done(plugin::expand(args.into(), item.into()))
}

/// Marks an impl block as the handlers of a plugin.
#[proc_macro_attribute]
pub fn handlers(args: TokenStream, item: TokenStream) -> TokenStream {
    done(handlers::expand(args.into(), item.into()))
}

/// Marks an impl block as the implementation of a contract that the
/// plugin provides. Each method has the shape of the contract's function in
/// the generated bindings, after `&mut self` and an optional `ctx: &mut Ctx`.
#[proc_macro_attribute]
pub fn provides(args: TokenStream, item: TokenStream) -> TokenStream {
    done(provides::expand(args.into(), item.into()))
}

/// Imports the calls of a contract that the manifest requires.
#[proc_macro]
pub fn contract(input: TokenStream) -> TokenStream {
    done(contract::expand(input.into()))
}
