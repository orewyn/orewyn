//! The dispatch that `#[orewyn::handlers]` writes for the marked methods.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{LitStr, Type};

use super::command::{self, CommandMethod};
use super::moderate;
use super::stations::station;
use super::suggests;

/// What one marked method is for.
pub(super) enum Role {
    Decide(LitStr),
    React(LitStr),
    World(LitStr),
    Interact,
    Moderate,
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

/// The methods of the trait impls that a handlers block gets.
#[derive(Default)]
pub(super) struct Traits {
    pub(super) handlers: Out,
    pub(super) blocks: Out,
    pub(super) composts: Out,
    pub(super) asks: Out,
    pub(super) stations: Out,
    pub(super) strikes: Out,
    pub(super) state: Out,
}

/// The bodies of the trait impls.
pub(super) fn impls(marked: &[Marked], commands: &[CommandMethod]) -> Traits {
    let mut decide = Vec::new();
    let mut react = Vec::new();
    let (mut world, mut interact) = (Vec::new(), Vec::new());
    let mut traits = Traits::default();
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
            Role::Moderate => interact.push(moderate::arm(name)),
            // After the handlers of single events, none of which may be one of its own.
            Role::Interact => interact.push(quote! {
                if let Some(ev) = ::orewyn::events::PlayerInteract::of(event) {
                    let d: ::orewyn::events::Decisions<::orewyn::events::PlayerInteract> =
                        self.#name(ctx, &ev);
                    return Some(d.into_list());
                }
            }),
            Role::Plain(p) => plain(p, name, &mut traits),
        }
    }
    if !commands.is_empty() {
        react.push(command::dispatch(commands));
        react.extend(suggests::dispatch(commands));
    }
    decide.extend(interact);
    if !decide.is_empty() {
        traits.handlers.push(quote! {
            fn decide(&mut self, ctx: &mut ::orewyn::Ctx, event: &::orewyn::events::Raised) -> ::core::option::Option<::orewyn::__private::Vec<::orewyn::events::Decision>> {
                #(#decide)*
                None
            }
        });
    }
    if !react.is_empty() {
        traits.handlers.push(quote! {
            fn react(&mut self, ctx: &mut ::orewyn::Ctx, reaction: &::orewyn::events::RawReaction) { #(#react)* }
        });
    }
    if !world.is_empty() {
        traits.handlers.push(quote! {
            fn world_event(&mut self, ctx: &mut ::orewyn::Ctx, event: &::orewyn::events::WorldEvent) { #(#world)* }
        });
    }
    traits
}

pub(super) type Out = Vec<TokenStream>;

/// The methods that forward one to one.
fn plain(role: &str, name: &syn::Ident, traits: &mut Traits) {
    let Traits {
        handlers,
        blocks,
        composts,
        asks,
        stations,
        strikes,
        state,
    } = traits;
    let label = name.to_string();
    let res = quote!(::core::result::Result);
    let bytes = quote!(::orewyn::__private::Vec<u8>);
    match role {
        "tick" => handlers.push(quote! { const TICKS: bool = true; fn tick(&mut self, ctx: &mut ::orewyn::Ctx) { let out = self.#name(ctx); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "random_tick" => blocks.push(quote! { fn random_tick(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos) { let out = self.#name(ctx, level, at); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "weather_tick" => blocks.push(quote! { fn weather_tick(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, falls: ::orewyn::blocks::Falls) { let out = self.#name(ctx, level, at, falls); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "scheduled_tick" => blocks.push(quote! { fn scheduled_tick(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos) { let out = self.#name(ctx, level, at); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "neighbour_changed" => blocks.push(quote! { fn neighbour_changed(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, source: ::orewyn::blocks::BlockState) { let out = self.#name(ctx, level, at, source); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "shape_changed" => blocks.push(quote! { fn shape_changed(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, side: ::orewyn::blocks::Side) { let out = self.#name(ctx, level, at, side); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "block_entity_tick" => blocks.push(quote! { fn block_entity_tick(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos) { let out = self.#name(ctx, level, at); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "visited" => blocks.push(quote! { fn visited(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos) { let out = self.#name(ctx, level, at); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "entity_inside" => blocks.push(quote! { fn entity_inside(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos) { let out = self.#name(ctx, level, at); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "stepped_on" => blocks.push(quote! { fn stepped_on(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, who: &::orewyn::events::HitTarget, sneaking: bool) { let out = self.#name(ctx, level, at, who, sneaking); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "fallen_on" => blocks.push(quote! { fn fallen_on(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, who: &::orewyn::events::HitTarget, fallen: f64) { let out = self.#name(ctx, level, at, who, fallen); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "doused" => blocks.push(quote! { fn doused(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, who: &::orewyn::events::HitTarget, may_interact: bool) { let out = self.#name(ctx, level, at, who, may_interact); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "placed" => blocks.push(quote! { fn placed(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, old: ::orewyn::blocks::BlockState) { let out = self.#name(ctx, level, at, old); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "removed" => blocks.push(quote! { fn removed(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, old: ::orewyn::blocks::BlockState) { let out = self.#name(ctx, level, at, old); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "block_event" => blocks.push(quote! { fn block_event(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, id: u8, param: u8) { let out = self.#name(ctx, level, at, id, param); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "moving_tick" => blocks.push(quote! { fn moving_tick(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos) { let out = self.#name(ctx, level, at); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "use_block" => blocks.push(quote! { fn use_block(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, used: ::orewyn::blocks::BlockUse, item: &str) -> ::core::option::Option<::orewyn::blocks::ItemCost> { self.#name(ctx, level, at, used, item) } }),
        "composted" => composts.push(quote! { fn composted(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, item: &str) -> bool { self.#name(ctx, level, at, item) } }),
        "dispensed" => blocks.push(quote! { fn dispensed(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, facing: u8, item: &str) -> ::core::option::Option<::orewyn::blocks::Dispense> { self.#name(ctx, level, at, facing, item) } }),
        "dispense_answered" => asks.push(quote! { fn dispense_answered(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, facing: u8, item: &str, answer: ::core::option::Option<::orewyn::blocks::Dispense>) { let out = self.#name(ctx, level, at, facing, item, answer); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "build_answered" => asks.push(quote! { fn build_answered(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, head: ::orewyn::blocks::BlockState, taken: bool) { let out = self.#name(ctx, level, at, head, taken); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "mob_tool_answered" => asks.push(quote! { fn mob_tool_answered(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, tool: ::orewyn::blocks::MobTool, wear: ::core::option::Option<u32>) { let out = self.#name(ctx, level, at, tool, wear); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "hold_use" => blocks.push(quote! { fn hold_use(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, used: ::orewyn::blocks::BlockUse, item: &str) -> u32 { self.#name(ctx, level, at, used, item) } }),
        "held_use" => blocks.push(quote! { fn held_use(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, held: ::orewyn::blocks::HeldUse, item: &str) -> u32 { self.#name(ctx, level, at, held, item) } }),
        "held_use_ended" => blocks.push(quote! { fn held_use_ended(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, held: ::orewyn::blocks::HeldUse, item: &str) { let out = self.#name(ctx, level, at, held, item); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "grow_tree" => blocks.push(quote! { fn grow_tree(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos) -> bool { self.#name(ctx, level, at) } }),
        "struck" => strikes.push(quote! { fn struck(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, strike: &::orewyn::blocks::Strike) -> ::orewyn::blocks::StrikeOutcome { self.#name(ctx, level, at, strike) } }),
        "lightning_struck" => strikes.push(quote! { fn lightning_struck(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos) -> bool { self.#name(ctx, level, at) } }),
        "bone_meal" => blocks.push(quote! { fn bone_meal(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos) -> bool { self.#name(ctx, level, at) } }),
        "built" => blocks.push(quote! { fn built(&mut self, ctx: &mut ::orewyn::Ctx, level: &mut ::orewyn::blocks::Level<'_>, at: ::orewyn::BlockPos, head: ::orewyn::blocks::BlockState, player: ::core::option::Option<::orewyn::handles::PlayerHandle>) -> bool { self.#name(ctx, level, at, head, player) } }),
        "smelt" | "brew" | "craft" | "enchant_offers" | "smith" | "forge" | "grind" | "weave" | "chart" | "beacon"
        | "conduit" | "fill_loot" => {
            stations.push(station(role, name));
        }
        "timer" => handlers.push(quote! { fn timer(&mut self, ctx: &mut ::orewyn::Ctx, name: &str) { let out = self.#name(ctx, name); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "command_ran" => handlers.push(quote! { fn command_ran(&mut self, ctx: &mut ::orewyn::Ctx, ran: &::orewyn::cmd::Ran) { let out = self.#name(ctx, ran); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "test_ended" => handlers.push(quote! { fn test_ended(&mut self, ctx: &mut ::orewyn::Ctx, ended: &::orewyn::game_tests::Ended) { let out = self.#name(ctx, ended); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "resolved" => handlers.push(quote! { fn resolved(&mut self, ctx: &mut ::orewyn::Ctx, resolved: &::orewyn::cmd::Resolved) { let out = self.#name(ctx, resolved); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "fetched_commands" => handlers.push(quote! { fn fetched_commands(&mut self, ctx: &mut ::orewyn::Ctx, listed: &::orewyn::cmd::Listed) { let out = self.#name(ctx, listed); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "database" => handlers.push(quote! { fn database(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::Answer<::orewyn::__private::Vec<::orewyn::db::Output>>) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "http" => handlers.push(quote! { fn http(&mut self, ctx: &mut ::orewyn::Ctx, request: &::orewyn::http::Incoming) { let out = self.#name(ctx, request); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "http_reply" => handlers.push(quote! { fn http_reply(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::Answer<::orewyn::http::Response>) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "profiled" => handlers.push(quote! { fn profiled(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::Answer<::core::option::Option<::orewyn::profiles::Profile>>) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "settings_changed" => handlers.push(quote! { fn settings_changed(&mut self, ctx: &mut ::orewyn::Ctx, changed: &::orewyn::settings::SettingsChanged) { let out = self.#name(ctx, changed); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "rendered" => handlers.push(quote! { fn rendered(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::Answer<::orewyn::__private::Vec<u8>>) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "job" => handlers.push(quote! { fn job(&mut self, ctx: &mut ::orewyn::Ctx, input: &[u8]) -> #res<#bytes, ::orewyn::Error> { self.#name(ctx, input) } }),
        "job_done" => handlers.push(quote! { fn job_done(&mut self, ctx: &mut ::orewyn::Ctx, done: &::orewyn::Answer<::orewyn::__private::Vec<u8>>) { let out = self.#name(ctx, done); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "data_packs_reloaded" => handlers.push(quote! { fn data_packs_reloaded(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::Answer<()>) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "saved" => handlers.push(quote! { fn saved(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::Answer<()>) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "cluster_done" => handlers.push(quote! { fn cluster_done(&mut self, ctx: &mut ::orewyn::Ctx, answer: &::orewyn::Answer<::orewyn::cluster::Plain>) { let out = self.#name(ctx, answer); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "located" => handlers.push(quote! { fn located(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::Answer<::core::option::Option<::orewyn::BlockPos>>) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "pathed" => handlers.push(quote! { fn pathed(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::Answer<::orewyn::__private::Vec<::orewyn::paths::PathAnswer>>) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "sensed" => handlers.push(quote! { fn sensed(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::Answer<::orewyn::__private::Vec<::orewyn::sensors::SenseAnswer>>) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "heard" => handlers.push(quote! { fn heard(&mut self, ctx: &mut ::orewyn::Ctx, heard: &[::orewyn::vibrations::Heard]) { let out = self.#name(ctx, heard); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "point_claimed" => handlers.push(quote! { fn point_claimed(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::Answer<bool>) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "data_read" => handlers.push(quote! { fn data_read(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::Answer<::orewyn::__private::Vec<::orewyn::nbt_data::Tag>>) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "item_slots_read" => handlers.push(quote! { fn item_slots_read(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::Answer<::orewyn::inventory::ItemSlots>) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "fetched_biomes" => handlers.push(quote! { fn fetched_biomes(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::Answer<::orewyn::__private::Vec<u32>>) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "grew" => handlers.push(quote! { fn grew(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::Answer<bool>) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "located_nearest" => handlers.push(quote! { fn located_nearest(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::Answer<::core::option::Option<::orewyn::blocks::Nearest>>) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "points_found" => handlers.push(quote! { fn points_found(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::Answer<::orewyn::__private::Vec<::orewyn::BlockPos>>) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "fetched" => handlers.push(quote! { fn fetched(&mut self, ctx: &mut ::orewyn::Ctx, reply: &::orewyn::Answer<::orewyn::__private::Vec<bool>>) { let out = self.#name(ctx, reply); ::orewyn::__private::Outcome::report(out, ctx, #label); } }),
        "start" => handlers.push(quote! { fn start(&mut self, ctx: &mut ::orewyn::Ctx) -> #res<(), ::orewyn::Error> { self.#name(ctx) } }),
        "save" => state.push(quote! { fn save(&mut self, ctx: &mut ::orewyn::Ctx) -> #res<#bytes, ::orewyn::Error> { self.#name(ctx) } }),
        _ => state.push(quote! { fn restore(&mut self, ctx: &mut ::orewyn::Ctx, from: &str, state: #bytes) -> #res<(), ::orewyn::Error> { self.#name(ctx, from, state) } }),
    }
}
