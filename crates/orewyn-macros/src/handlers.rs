//! `#[orewyn::handlers]`: finds the handler methods of an impl block and
//! writes the dispatch of the plugin.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Error, ItemImpl, LitStr, Result, parse::Parser};

use crate::manifest::{self, Manifest};

mod arguments;
mod collect;
mod command;
mod dispatch;
mod suggests;
use dispatch::{Role, impls};

const PLAIN: [&str; 35] = [
    "random_tick",
    "scheduled_tick",
    "neighbour_changed",
    "shape_changed",
    "entity_inside",
    "placed",
    "removed",
    "block_event",
    "use_block",
    "smelt",
    "brew",
    "enchant_offers",
    "tick",
    "timer",
    "message",
    "database",
    "located",
    "pathed",
    "sensed",
    "rendered",
    "job",
    "job_done",
    "cluster_done",
    "profiled",
    "settings_changed",
    "http",
    "http_reply",
    "fetched",
    "start",
    "save",
    "restore",
    "merge_out",
    "merge_in",
    "split_out",
    "split_in",
];

/// The plain methods that are hooks of the `block-plugin` world.
const BLOCKS: [&str; 12] = [
    "random_tick",
    "scheduled_tick",
    "neighbour_changed",
    "shape_changed",
    "entity_inside",
    "placed",
    "removed",
    "block_event",
    "use_block",
    "smelt",
    "brew",
    "enchant_offers",
];

/// The plain methods that are hooks of the `scoped-plugin` world.
const HOOKS: [&str; 6] = [
    "save",
    "restore",
    "merge_out",
    "merge_in",
    "split_out",
    "split_in",
];

pub fn expand(args: TokenStream, item: TokenStream) -> Result<TokenStream> {
    let mut id = None;
    if !args.is_empty() {
        syn::meta::parser(|m| {
            if m.path.is_ident("id") {
                id = Some(m.value()?.parse::<LitStr>()?.value());
                Ok(())
            } else {
                Err(m.error("the only argument is id = \"vendor:name\""))
            }
        })
        .parse2(args)?;
    }
    let mut imp: ItemImpl = syn::parse2(item)?;
    let manifest = Manifest::load()?;
    let collect::Found {
        marked,
        commands,
        errors,
    } = collect::methods(&mut imp, &manifest, id.as_deref())?;
    let lines: Vec<TokenStream> = if commands.is_empty() {
        Vec::new()
    } else {
        let plugin = manifest::id_of(manifest.plugin(id.as_deref())?);
        commands
            .iter()
            .map(|c| command::section_line(&plugin, c))
            .collect()
    };
    let needs_commands = (!commands.is_empty()).then(|| quote!(::orewyn::__require_commands!();));
    let self_ty = &imp.self_ty;
    // After an error the plugin still gets its traits, so that the error is the only one.
    let errors = errors.map(Error::into_compile_error);
    let marked = if errors.is_some() { Vec::new() } else { marked };
    let commands = if errors.is_some() {
        Vec::new()
    } else {
        commands
    };
    let (handlers, state, region) = impls(&marked, &commands);
    // Without the scoped world these methods are never called.
    let needs_hooks = marked
        .iter()
        .any(|m| matches!(m.role, Role::Plain(n) if HOOKS.contains(&n)))
        .then(|| quote!(::orewyn::__require_hooks!();));
    let needs_blocks = marked
        .iter()
        .any(|m| matches!(m.role, Role::Plain(n) if BLOCKS.contains(&n)))
        .then(|| quote!(::orewyn::__require_blocks!();));
    Ok(quote! {
        #errors
        #needs_blocks
        #needs_hooks
        #needs_commands
        #(#lines)*
        #imp

        impl ::orewyn::plugin::Handlers for #self_ty { #handlers }
        impl ::orewyn::hooks::StateHooks for #self_ty { #state }
        impl ::orewyn::hooks::RegionHooks for #self_ty { #region }
    })
}
