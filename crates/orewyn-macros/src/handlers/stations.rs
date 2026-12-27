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
        "beacon" => {
            quote! { fn beacon(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, beacon: &::orewyn::blocks::Beacon, near: &[::orewyn::blocks::Nearby]) -> ::orewyn::__private::Vec<::orewyn::blocks::Gift> { self.#name(ctx, level, at, beacon, near) } }
        }
        _ => {
            quote! { fn conduit(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, frame: u8, near: &[::orewyn::blocks::Nearby]) -> ::orewyn::__private::Vec<::orewyn::blocks::Gift> { self.#name(ctx, level, at, frame, near) } }
        }
    }
}
