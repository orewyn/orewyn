//! The station hooks, which `#[orewyn::handlers]` writes into their own trait.

use proc_macro2::TokenStream;
use quote::quote;

/// The method of the trait that forwards the station hook `role`.
pub(super) fn station(role: &str, name: &syn::Ident) -> TokenStream {
    match role {
        "smelt" => {
            quote! { fn smelt(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, input: &::orewyn::items::Item) -> ::core::option::Option<::orewyn::blocks::Smelted> { self.#name(ctx, level, at, input) } }
        }
        "brew" => {
            quote! { fn brew(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, ingredient: &::orewyn::items::Item, bottles: &[::core::option::Option<::orewyn::items::Item>; 3]) -> ::core::option::Option<::orewyn::blocks::Brewed> { self.#name(ctx, level, at, ingredient, bottles) } }
        }
        "enchant_offers" => {
            quote! { fn enchant_offers(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, player: ::orewyn::handles::PlayerHandle, item: &::orewyn::items::Item, seed: u32) -> [::core::option::Option<::orewyn::blocks::EnchantOffer>; 3] { self.#name(ctx, level, at, player, item, seed) } }
        }
        "craft" => {
            quote! { fn craft(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, grid: &[::core::option::Option<::orewyn::items::Item>]) -> ::core::option::Option<::orewyn::recipe::Crafted> { self.#name(ctx, level, grid) } }
        }
        "smith" => {
            quote! { fn smith(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, items: &[::core::option::Option<::orewyn::items::Item>; 3]) -> ::core::option::Option<::orewyn::items::Item> { self.#name(ctx, level, at, items) } }
        }
        "forge" => {
            quote! { fn forge(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, forging: &::orewyn::blocks::Forging) -> ::core::option::Option<::orewyn::blocks::Forged> { self.#name(ctx, level, at, forging) } }
        }
        "grind" => {
            quote! { fn grind(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, items: &[::core::option::Option<::orewyn::items::Item>; 2]) -> ::core::option::Option<::orewyn::blocks::Ground> { self.#name(ctx, level, at, items) } }
        }
        "weave" => {
            quote! { fn weave(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, items: &[::core::option::Option<::orewyn::items::Item>; 3], pattern: &str) -> ::core::option::Option<::orewyn::items::Item> { self.#name(ctx, level, at, items, pattern) } }
        }
        "chart" => {
            quote! { fn chart(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, items: &[::core::option::Option<::orewyn::items::Item>; 2]) -> ::core::option::Option<::orewyn::blocks::Charted> { self.#name(ctx, level, at, items) } }
        }
        "beacon" => {
            quote! { fn beacon(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, beacon: &::orewyn::blocks::Beacon, near: &[::orewyn::blocks::Nearby]) -> ::orewyn::__private::Vec<::orewyn::blocks::Gift> { self.#name(ctx, level, at, beacon, near) } }
        }
        "fill_loot" => {
            quote! { fn fill_loot(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, fill: &::orewyn::blocks::ContainerFill) -> ::core::option::Option<::orewyn::loot::ContainerLoot> { self.#name(ctx, level, at, fill) } }
        }
        _ => {
            quote! { fn conduit(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, frame: u8, near: &[::orewyn::blocks::Nearby]) -> ::orewyn::__private::Vec<::orewyn::blocks::Gift> { self.#name(ctx, level, at, frame, near) } }
        }
    }
}
