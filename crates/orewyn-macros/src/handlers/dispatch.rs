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

/// A `Reaction<'_, E>` argument names `E`; any other type is the event itself.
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

/// The plain methods that answer for a claimed station block.
const STATIONS: [&str; 5] = ["smelt", "brew", "enchant_offers", "smith", "forge"];

/// The bodies of the three trait impls: handlers, station handlers and state hooks.
pub(super) fn impls(marked: &[Marked], commands: &[CommandMethod]) -> [TokenStream; 3] {
    let mut decide = Vec::new();
    let mut react = Vec::new();
    let mut world = Vec::new();
    let mut interact = Vec::new();
    let (mut handlers, mut stations, mut state) = (Vec::new(), Vec::new(), Vec::new());
    for m in marked {
        let name = &m.name;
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
                        self.#name(ctx, &r);
                    }
                });
            }
            Role::World(e) => {
                let wanted = e.value();
                world.push(quote! {
                    if event.kind.event_name() == #wanted {
                        self.#name(ctx, event);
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
            Role::Plain(p) if STATIONS.contains(p) => plain(p, name, &mut stations, &mut state),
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
    [handlers, stations, state].map(|methods| quote!(#(#methods)*))
}

type Out = Vec<TokenStream>;

/// The methods that forward one to one.
fn plain(role: &str, name: &syn::Ident, handlers: &mut Out, state: &mut Out) {
    let res = quote!(::core::result::Result);
    let bytes = quote!(::orewyn::__private::Vec<u8>);
    match role {
        "tick" => handlers.push(quote! { const TICKS: bool = true; fn tick(&mut self, ctx: &mut ::orewyn::Ctx) { self.#name(ctx); } }),
        "random_tick" => handlers.push(quote! { fn random_tick(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos) { self.#name(ctx, level, at); } }),
        "scheduled_tick" => handlers.push(quote! { fn scheduled_tick(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos) { self.#name(ctx, level, at); } }),
        "neighbour_changed" => handlers.push(quote! { fn neighbour_changed(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos) { self.#name(ctx, level, at); } }),
        "shape_changed" => handlers.push(quote! { fn shape_changed(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos) { self.#name(ctx, level, at); } }),
        "entity_inside" => handlers.push(quote! { fn entity_inside(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos) { self.#name(ctx, level, at); } }),
        "placed" => handlers.push(quote! { fn placed(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, old: ::orewyn::blocks::BlockState) { self.#name(ctx, level, at, old); } }),
        "removed" => handlers.push(quote! { fn removed(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, old: ::orewyn::blocks::BlockState) { self.#name(ctx, level, at, old); } }),
        "block_event" => handlers.push(quote! { fn block_event(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, id: u8, param: u8) { self.#name(ctx, level, at, id, param); } }),
        "use_block" => handlers.push(quote! { fn use_block(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, used: ::orewyn::blocks::BlockUse, item: &str) -> bool { self.#name(ctx, level, at, used, item) } }),
        "smelt" => handlers.push(quote! { fn smelt(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, input: &::orewyn::items::Item) -> ::core::option::Option<::orewyn::blocks::Smelted> { self.#name(ctx, level, at, input) } }),
        "brew" => handlers.push(quote! { fn brew(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, ingredient: &::orewyn::items::Item, bottles: &[::core::option::Option<::orewyn::items::Item>; 3]) -> ::core::option::Option<::orewyn::blocks::Brewed> { self.#name(ctx, level, at, ingredient, bottles) } }),
        "enchant_offers" => handlers.push(quote! { fn enchant_offers(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, player: ::orewyn::handles::PlayerHandle, item: &::orewyn::items::Item, seed: u32) -> [::core::option::Option<::orewyn::blocks::EnchantOffer>; 3] { self.#name(ctx, level, at, player, item, seed) } }),
        "smith" => handlers.push(quote! { fn smith(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, items: &[::core::option::Option<::orewyn::items::Item>; 3]) -> ::core::option::Option<::orewyn::items::Item> { self.#name(ctx, level, at, items) } }),
        "forge" => handlers.push(quote! { fn forge(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, forging: &::orewyn::blocks::Forging) -> ::core::option::Option<::orewyn::blocks::Forged> { self.#name(ctx, level, at, forging) } }),
        "timer" => handlers.push(quote! { fn timer(&mut self, ctx: &mut ::orewyn::Ctx, name: &str) { self.#name(ctx, name); } }),
        "command_ran" => handlers.push(quote! { fn command_ran(&mut self, ctx: &mut ::orewyn::Ctx, ran: &::orewyn::cmd::Ran) { self.#name(ctx, ran); } }),
        "resolved" => handlers.push(quote! { fn resolved(&mut self, ctx: &mut ::orewyn::Ctx, resolved: &::orewyn::cmd::Resolved) { self.#name(ctx, resolved); } }),
        "database" => handlers.push(quote! { fn database(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::db::Reply) { self.#name(ctx, reply); } }),
        "http" => handlers.push(quote! { fn http(&mut self, ctx: &mut ::orewyn::Ctx, request: &::orewyn::http::Incoming) { self.#name(ctx, request); } }),
        "http_reply" => handlers.push(quote! { fn http_reply(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::http::Reply) { self.#name(ctx, reply); } }),
        "profiled" => handlers.push(quote! { fn profiled(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::profiles::Profiled) { self.#name(ctx, reply); } }),
        "settings_changed" => handlers.push(quote! { fn settings_changed(&mut self, ctx: &mut ::orewyn::Ctx, changed: &::orewyn::settings::SettingsChanged) { self.#name(ctx, changed); } }),
        "rendered" => handlers.push(quote! { fn rendered(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::images::Rendered) { self.#name(ctx, reply); } }),
        "job" => handlers.push(quote! { fn job(&mut self, ctx: &mut ::orewyn::Ctx, input: &[u8]) -> #res<#bytes, ::orewyn::Error> { self.#name(ctx, input) } }),
        "job_done" => handlers.push(quote! { fn job_done(&mut self, ctx: &mut ::orewyn::Ctx, done: &::orewyn::jobs::Done) { self.#name(ctx, done); } }),
        "cluster_done" => handlers.push(quote! { fn cluster_done(&mut self, ctx: &mut ::orewyn::Ctx, answer: &::orewyn::cluster::Answer) { self.#name(ctx, answer); } }),
        "located" => handlers.push(quote! { fn located(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::structures::Located) { self.#name(ctx, reply); } }),
        "pathed" => handlers.push(quote! { fn pathed(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::paths::Pathed) { self.#name(ctx, reply); } }),
        "sensed" => handlers.push(quote! { fn sensed(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::sensors::Sensing) { self.#name(ctx, reply); } }),
        "points_found" => handlers.push(quote! { fn points_found(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::blocks::Points) { self.#name(ctx, reply); } }),
        "fetched" => handlers.push(quote! { fn fetched(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::blocks::Fetched) { self.#name(ctx, reply); } }),
        "start" => handlers.push(quote! { fn start(&mut self, ctx: &mut ::orewyn::Ctx) -> #res<(), ::orewyn::Error> { self.#name(ctx) } }),
        "save" => state.push(quote! { fn save(&mut self, ctx: &mut ::orewyn::Ctx) -> #res<#bytes, ::orewyn::Error> { self.#name(ctx) } }),
        _ => state.push(quote! { fn restore(&mut self, ctx: &mut ::orewyn::Ctx, from: &str, state: #bytes) -> #res<(), ::orewyn::Error> { self.#name(ctx, from, state) } }),
    }
}
