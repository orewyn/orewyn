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
mod moderate;
mod stations;
mod suggests;
use dispatch::{Role, Traits, impls};

const PLAIN: [&str; 32] = [
    "tick",
    "timer",
    "database",
    "command_ran",
    "test_ended",
    "resolved",
    "fetched_commands",
    "located",
    "pathed",
    "sensed",
    "heard",
    "rendered",
    "job",
    "job_done",
    "data_packs_reloaded",
    "saved",
    "cluster_done",
    "profiled",
    "settings_changed",
    "http",
    "http_reply",
    "fetched",
    "points_found",
    "located_nearest",
    "fetched_biomes",
    "point_claimed",
    "grew",
    "data_read",
    "item_slots_read",
    "start",
    "save",
    "restore",
];

/// The plain methods that are hooks of the `block-plugin` world.
const BLOCKS: [&str; 41] = [
    "random_tick",
    "weather_tick",
    "minecart_tick",
    "scheduled_tick",
    "neighbour_changed",
    "shape_changed",
    "block_entity_tick",
    "visited",
    "entity_inside",
    "stepped_on",
    "fallen_on",
    "doused",
    "placed",
    "removed",
    "block_event",
    "moving_tick",
    "use_block",
    "dispensed",
    "dispense_answered",
    "build_answered",
    "composted",
    "hold_use",
    "held_use",
    "held_use_ended",
    "struck",
    "lightning_struck",
    "bone_meal",
    "grow_tree",
    "built",
    "smelt",
    "brew",
    "craft",
    "enchant_offers",
    "smith",
    "forge",
    "grind",
    "weave",
    "chart",
    "beacon",
    "conduit",
    "fill_loot",
];

/// The plain methods that are hooks of the `stateful-world-plugin` world.
const HOOKS: [&str; 2] = ["save", "restore"];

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
            .map(|c| command::section_lines(&plugin, c))
            .collect()
    };
    let needs_commands = (!commands.is_empty()).then(|| quote!(::orewyn::__require_commands!();));
    let moderates = marked.iter().any(|m| matches!(m.role, Role::Moderate));
    let moderation = if moderates {
        let plugin = manifest::id_of(manifest.plugin(id.as_deref())?);
        Some(moderate::section_lines(&plugin))
    } else {
        None
    };
    let self_ty = &imp.self_ty;
    // After an error the plugin still gets its traits, so that the error is the only one.
    let errors = errors.map(Error::into_compile_error);
    let marked = if errors.is_some() { Vec::new() } else { marked };
    let commands = if errors.is_some() {
        Vec::new()
    } else {
        commands
    };
    let Traits {
        handlers,
        blocks,
        composts,
        asks,
        minecarts,
        stations,
        strikes,
        state,
    } = impls(&marked, &commands);
    // Without the stateful world these methods are never called.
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
        #moderation
        #(#lines)*
        #imp

        impl ::orewyn::plugin::Handlers for #self_ty { #(#handlers)* }
        impl ::orewyn::plugin::BlockHandlers for #self_ty { #(#blocks)* }
        impl ::orewyn::plugin::CompostHandlers for #self_ty { #(#composts)* }
        impl ::orewyn::plugin::AskHandlers for #self_ty { #(#asks)* }
        impl ::orewyn::plugin::MinecartHandlers for #self_ty { #(#minecarts)* }
        impl ::orewyn::plugin::StationHandlers for #self_ty { #(#stations)* }
        impl ::orewyn::plugin::StrikeHandlers for #self_ty { #(#strikes)* }
        impl ::orewyn::hooks::StateHooks for #self_ty { #(#state)* }
    })
}

#[cfg(test)]
mod tests {
    use super::{BLOCKS, PLAIN};

    #[test]
    fn the_rustdoc_lists_every_attribute() {
        let docs = include_str!("lib.rs");
        let events = [
            "on(",
            "react(",
            "on_world(",
            "interact",
            "moderate",
            "command(",
            "suggests(",
        ];
        for name in PLAIN.iter().chain(&BLOCKS).chain(&events) {
            let row = format!("/// | `#[orewyn::{name}");
            assert!(docs.contains(&row), "no row for {name}");
        }
    }
}
