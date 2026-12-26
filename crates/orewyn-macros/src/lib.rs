//! Preview: this API changes before 0.7.3.
//!
//! The attribute macros of the orewyn SDK. Use them through the `orewyn` crate:
//!
//! - `#[orewyn::plugin]` on a struct makes it a plugin of `orewyn.toml`.
//! - `#[orewyn::handlers]` on an impl block finds the handler methods
//!   (`#[orewyn::on("event")]`, `#[orewyn::react("event")]`,
//!   `#[orewyn::on_world("event")]`, `#[orewyn::tick]`, `#[orewyn::message]`, `#[orewyn::timer]`, `#[orewyn::random_tick]` and the other block hooks (`#[orewyn::scheduled_tick]`, `#[orewyn::neighbour_changed]`, `#[orewyn::shape_changed]`, `#[orewyn::entity_inside]`, `#[orewyn::placed]`, `#[orewyn::removed]`, `#[orewyn::block_event]`, `#[orewyn::use_block]`), the station hooks `#[orewyn::smelt]`, `#[orewyn::brew]` and `#[orewyn::enchant_offers]`, `#[orewyn::database]`,
//!   `#[orewyn::located]`, `#[orewyn::pathed]`, `#[orewyn::sensed]`, `#[orewyn::rendered]`, `#[orewyn::job]`, `#[orewyn::job_done]`, `#[orewyn::cluster_done]`, `#[orewyn::profiled]`, `#[orewyn::settings_changed]`, `#[orewyn::http]`, `#[orewyn::http_reply]`, `#[orewyn::fetched]`,
//!   `#[orewyn::start]` and the hooks `#[orewyn::save]`, `#[orewyn::restore]`,
//!   `#[orewyn::merge_out]`, `#[orewyn::merge_in]`, `#[orewyn::split_out]`,
//!   `#[orewyn::split_in]`) and the commands (`#[orewyn::command("name <arg:kind>")]`).
//! - `#[orewyn::provides("vendor:pkg/iface@1.0")]` on an impl block exports a contract.
//! - `orewyn::contract!("vendor:pkg/iface@1.0")` imports the calls of a contract.
//!
//! Each macro reads `orewyn.toml` at compile time and fails the build, with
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

/// Marks a struct as a plugin of `orewyn.toml`. The plugin needs `Default`; the
/// macro derives it when the struct does not.
///
/// Takes `id = "vendor:name"` when `orewyn.toml` has more than one `[[plugin]]`.
#[proc_macro_attribute]
pub fn plugin(args: TokenStream, item: TokenStream) -> TokenStream {
    done(plugin::expand(args.into(), item.into()))
}

/// Marks an impl block as the handlers of a plugin.
#[proc_macro_attribute]
pub fn handlers(args: TokenStream, item: TokenStream) -> TokenStream {
    done(handlers::expand(args.into(), item.into()))
}

/// Makes a method of a `#[orewyn::handlers]` block complete an argument of a command,
/// as `#[orewyn::suggests("warp <place:word>", "place")]`. See `orewyn::cmd`.
///
/// The handlers macro reads it, so on any other item it is an error.
#[proc_macro_attribute]
pub fn suggests(_args: TokenStream, item: TokenStream) -> TokenStream {
    let mut out: TokenStream = quote::quote! {
        ::core::compile_error!("#[orewyn::suggests] goes on a method of a #[orewyn::handlers] impl block");
    }
    .into();
    out.extend([item]);
    out
}

/// Makes a method of a `#[orewyn::handlers]` block a command, such as
/// `#[orewyn::command("warp <place:spawn|arena>", level = 2)]`. See `orewyn::cmd`.
///
/// The handlers macro reads it, so on any other item it is an error.
#[proc_macro_attribute]
pub fn command(_args: TokenStream, item: TokenStream) -> TokenStream {
    let mut out: TokenStream = quote::quote! {
        ::core::compile_error!("#[orewyn::command] goes on a method of a #[orewyn::handlers] impl block");
    }
    .into();
    out.extend([item]);
    out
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
