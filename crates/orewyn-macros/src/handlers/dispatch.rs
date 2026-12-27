//! The dispatch that `#[orewyn::handlers]` writes for the marked methods.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{LitStr, Type};

use super::command::{self, CommandMethod};
use super::suggests;

/// What one marked method is for.
pub(super) enum Role {
    Decide(LitStr),
    React(LitStr),
    World(LitStr),
    Interact,
    Plain(&'static str),
}

/// A method with its role and, for an event handler, its event type.
pub(super) struct Marked {
    pub(super) name: syn::Ident,
    pub(super) role: Role,
    pub(super) event: Option<Type>,
}

/// A `Reaction<'_, E>` argument names `E`. Every other type is the event itself.
fn reaction_event(ty: &Type) -> Type {
    if let Type::Path(p) = ty
        && let Some(seg) = p.path.segments.last()
        && seg.ident == "Reaction"
        && let syn::PathArguments::AngleBracketed(a) = &seg.arguments
    {
        for arg in &a.args {
            if let syn::GenericArgument::Type(t) = arg {
                return t.clone();
            }
        }
    }
    ty.clone()
}

/// The bodies of the two trait impls: handlers and state hooks.
pub(super) fn impls(marked: &[Marked], commands: &[CommandMethod]) -> (TokenStream, TokenStream) {
    let mut decide = Vec::new();
    let mut react = Vec::new();
    let mut world = Vec::new();
    let mut interact = Vec::new();
    let (mut handlers, mut state) = (Vec::new(), Vec::new());
    for m in marked {
        let name = &m.name;
        let label = name.to_string();
        let ty = m.event.as_ref();
        match &m.role {
            Role::Decide(e) => {
                let Some(ty) = ty else { continue };
                let wanted = e.value();
                decide.push(quote! {
                    const _: () = ::core::assert!(
                        ::orewyn::events::same_name(<#ty as ::orewyn::events::Event>::NAME, #wanted),
                        "the event type of this handler is not the event that #[orewyn::on] names"
                    );
                    if let Some(ev) = <#ty as ::orewyn::events::Event>::from_raised(event) {
                        let d: ::orewyn::events::Decisions<#ty> = self.#name(ctx, ev);
                        return Some(d.into_list());
                    }
                });
            }
            Role::React(_) => {
                let Some(ty) = ty else { continue };
                let event = reaction_event(ty);
                react.push(quote! {
                    if let Some(r) = reaction.typed::<#event>() {
                        let out = self.#name(ctx, &r);
                        ::orewyn::__private::Outcome::report(out, ctx, #label);
                    }
                });
            }
            Role::World(e) => {
                let wanted = e.value();
                world.push(quote! {
                    if event.kind.event_name() == #wanted {
                        let out = self.#name(ctx, event);
                        ::orewyn::__private::Outcome::report(out, ctx, #label);
                    }
                });
            }
            // After the handlers of single events, none of which may be one of its own.
            Role::Interact => interact.push(quote! {
                if let Some(ev) = ::orewyn::events::PlayerInteract::of(event) {
                    let d: ::orewyn::events::Decisions<::orewyn::events::PlayerInteract> =
                        self.#name(ctx, &ev);
                    return Some(d.into_list());
                }
            }),
            Role::Plain(p) => plain(p, name, &mut handlers, &mut state),
        }
    }
    if !commands.is_empty() {
        react.push(command::dispatch(commands));
        react.extend(suggests::dispatch(commands));
    }
    decide.extend(interact);
    if !decide.is_empty() {
        handlers.push(quote! {
            fn decide(&mut self, ctx: &mut ::orewyn::Ctx, event: &::orewyn::events::Raised) -> ::core::option::Option<::orewyn::__private::Vec<::orewyn::events::Decision>> {
                #(#decide)*
                None
            }
        });
    }
    if !react.is_empty() {
        handlers.push(quote! {
            fn react(&mut self, ctx: &mut ::orewyn::Ctx, reaction: &::orewyn::events::RawReaction) { #(#react)* }
        });
    }
    if !world.is_empty() {
        handlers.push(quote! {
            fn world_event(&mut self, ctx: &mut ::orewyn::Ctx, event: &::orewyn::events::WorldEvent) { #(#world)* }
        });
    }
    (quote!(#(#handlers)*), quote!(#(#state)*))
}

type Out = Vec<TokenStream>;

/// The methods that forward one to one.
fn plain(role: &str, name: &syn::Ident, handlers: &mut Out, state: &mut Out) {
    let label = name.to_string();
    let res = quote!(::core::result::Result);
    let bytes = quote!(::orewyn::__private::Vec<u8>);
    match role {
        "tick" => handlers.push(quote! { const TICKS: bool = true; fn tick(&mut self, ctx: &mut ::orewyn::Ctx) { let out = self.#name(ctx); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "random_tick" => handlers.push(quote! { fn random_tick(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos) { let out = self.#name(ctx, level, at); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "scheduled_tick" => handlers.push(quote! { fn scheduled_tick(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos) { let out = self.#name(ctx, level, at); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "neighbour_changed" => handlers.push(quote! { fn neighbour_changed(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos) { let out = self.#name(ctx, level, at); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "shape_changed" => handlers.push(quote! { fn shape_changed(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos) { let out = self.#name(ctx, level, at); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "entity_inside" => handlers.push(quote! { fn entity_inside(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos) { let out = self.#name(ctx, level, at); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "placed" => handlers.push(quote! { fn placed(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, old: ::orewyn::blocks::BlockState) { let out = self.#name(ctx, level, at, old); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "removed" => handlers.push(quote! { fn removed(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, old: ::orewyn::blocks::BlockState) { let out = self.#name(ctx, level, at, old); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "block_event" => handlers.push(quote! { fn block_event(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, id: u8, param: u8) { let out = self.#name(ctx, level, at, id, param); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "use_block" => handlers.push(quote! { fn use_block(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, used: ::orewyn::blocks::BlockUse, item: &str) -> bool { self.#name(ctx, level, at, used, item) } }),
        "smelt" => handlers.push(quote! { fn smelt(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, input: &::orewyn::items::Item) -> ::core::option::Option<::orewyn::blocks::Smelted> { self.#name(ctx, level, at, input) } }),
        "brew" => handlers.push(quote! { fn brew(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, ingredient: &::orewyn::items::Item, bottles: &[::core::option::Option<::orewyn::items::Item>; 3]) -> ::core::option::Option<::orewyn::blocks::Brewed> { self.#name(ctx, level, at, ingredient, bottles) } }),
        "enchant_offers" => handlers.push(quote! { fn enchant_offers(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, player: ::orewyn::handles::PlayerHandle, item: &::orewyn::items::Item, seed: u32) -> [::core::option::Option<::orewyn::blocks::EnchantOffer>; 3] { self.#name(ctx, level, at, player, item, seed) } }),
        "timer" => handlers.push(quote! { fn timer(&mut self, ctx: &mut ::orewyn::Ctx, name: &str) { let out = self.#name(ctx, name); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "command_ran" => handlers.push(quote! { fn command_ran(&mut self, ctx: &mut ::orewyn::Ctx, ran: &::orewyn::cmd::Ran) { let out = self.#name(ctx, ran); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "resolved" => handlers.push(quote! { fn resolved(&mut self, ctx: &mut ::orewyn::Ctx, resolved: &::orewyn::cmd::Resolved) { let out = self.#name(ctx, resolved); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "database" => handlers.push(quote! { fn database(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::db::Reply) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "http" => handlers.push(quote! { fn http(&mut self, ctx: &mut ::orewyn::Ctx, request: &::orewyn::http::Incoming) { let out = self.#name(ctx, request); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "http_reply" => handlers.push(quote! { fn http_reply(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::http::Reply) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "profiled" => handlers.push(quote! { fn profiled(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::profiles::Profiled) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "settings_changed" => handlers.push(quote! { fn settings_changed(&mut self, ctx: &mut ::orewyn::Ctx, changed: &::orewyn::settings::SettingsChanged) { let out = self.#name(ctx, changed); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "rendered" => handlers.push(quote! { fn rendered(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::images::Rendered) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "job" => handlers.push(quote! { fn job(&mut self, ctx: &mut ::orewyn::Ctx, input: &[u8]) -> #res<#bytes, ::orewyn::Error> { self.#name(ctx, input) } }),
        "job_done" => handlers.push(quote! { fn job_done(&mut self, ctx: &mut ::orewyn::Ctx, done: &::orewyn::jobs::Done) { let out = self.#name(ctx, done); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "cluster_done" => handlers.push(quote! { fn cluster_done(&mut self, ctx: &mut ::orewyn::Ctx, answer: &::orewyn::cluster::Answer) { let out = self.#name(ctx, answer); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "located" => handlers.push(quote! { fn located(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::structures::Located) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "pathed" => handlers.push(quote! { fn pathed(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::paths::Pathed) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "sensed" => handlers.push(quote! { fn sensed(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::sensors::Sensing) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "points_found" => handlers.push(quote! { fn points_found(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::blocks::Points) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "fetched" => handlers.push(quote! { fn fetched(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::blocks::Fetched) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "start" => handlers.push(quote! { fn start(&mut self, ctx: &mut ::orewyn::Ctx) -> #res<(), ::orewyn::Error> { self.#name(ctx) } }),
        "save" => state.push(quote! { fn save(&mut self, ctx: &mut ::orewyn::Ctx) -> #res<#bytes, ::orewyn::Error> { self.#name(ctx) } }),
        _ => state.push(quote! { fn restore(&mut self, ctx: &mut ::orewyn::Ctx, from: &str, state: #bytes) -> #res<(), ::orewyn::Error> { self.#name(ctx, from, state) } }),
    }
}
