//! Preview: this API can still change.
//!
//! The attribute macros of the Orewyn SDK. Use them through the `orewyn` crate:
//!
//! - `#[orewyn::plugin]` on a struct makes it a plugin of `orewyn.toml`.
//! - `#[orewyn::handlers]` on an impl block finds the handler methods and the commands.
//!   [`macro@handlers`] lists the attribute of each kind of handler.
//! - `#[orewyn::provides("vendor:pkg/iface@1.0")]` on an impl block exports a contract.
//! - `orewyn::contract!("vendor:pkg/iface@1.0")` imports the calls of a contract.
//!
//! Each macro reads `orewyn.toml` at compile time. The build fails, with the file and the line, in
//! these cases:
//!
//! - The manifest does not parse.
//! - A handler is for an event that the plugin does not subscribe to.
//! - The code uses a contract that the manifest does not declare.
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

/// Marks a struct as a plugin of `orewyn.toml`. The plugin needs `Default`. If the struct does not
/// derive it, the macro does.
///
/// Takes `id = "vendor:name"` when `orewyn.toml` has more than one `[[plugin]]`.
#[proc_macro_attribute]
pub fn plugin(args: TokenStream, item: TokenStream) -> TokenStream {
    done(plugin::expand(args.into(), item.into()))
}

/// Marks an impl block as the handlers of a plugin.
///
/// Each handler is a method with one of these attributes. Its first arguments are `&mut self`
/// and `ctx: &mut Ctx`. The table gives the arguments that follow, and the result. A method with
/// no result in the table returns `()` or `Result<(), E>`. The log gets the error.
///
/// | Attribute | The host calls the method | More arguments and result |
/// |---|---|---|
/// | `#[orewyn::start]` | once for each copy, before any other call | `-> Result<(), Error>` |
/// | `#[orewyn::on("event")]` | to decide on an event | `event: &E` `-> Decisions<E>` |
/// | `#[orewyn::react("event")]` | after an event that no plugin cancelled | `reaction: &Reaction<'_, E>` |
/// | `#[orewyn::on_world("event")]` | after something happened in a world | `event: &WorldEvent` |
/// | `#[orewyn::interact]` | to decide on a click or a step | `event: &PlayerInteract` `-> Decisions<PlayerInteract>` |
/// | `#[orewyn::moderate]` | about every text that a player types | `text: &TypedText` `-> Verdict` |
/// | `#[orewyn::command("pattern")]` | when a line matches the pattern | see `orewyn::cmd` |
/// | `#[orewyn::suggests("pattern", "argument")]` | to complete an argument | see `orewyn::cmd` |
/// | `#[orewyn::tick]` | for `orewyn:instance/tick`, which it subscribes to | none |
/// | `#[orewyn::timer]` | when a timer is due | `name: &str` |
/// | `#[orewyn::command_ran]` | when a line that the plugin ran has a result | `ran: &Ran` |
/// | `#[orewyn::test_ended]` | when a game test that the plugin ran ended | `ended: &Ended` |
/// | `#[orewyn::resolved]` | with the values that `Ctx::resolve` asked for | `resolved: &Resolved` |
/// | `#[orewyn::fetched_commands]` | with the commands that `Ctx::fetch_commands` asked for | `listed: &Listed` |
/// | `#[orewyn::database]` | with the answer of the database | `reply: &Answer<Vec<db::Output>>` |
/// | `#[orewyn::http]` | when an HTTP request for the plugin arrives | `request: &Incoming` |
/// | `#[orewyn::http_reply]` | with the answer to an HTTP request of the plugin | `reply: &Answer<http::Response>` |
/// | `#[orewyn::profiled]` | with the profile that a lookup asked for | `reply: &Answer<Option<Profile>>` |
/// | `#[orewyn::settings_changed]` | when a file of the plugin's folder changed | `changed: &SettingsChanged` |
/// | `#[orewyn::rendered]` | with a picture | `reply: &Answer<Vec<u8>>` |
/// | `#[orewyn::job]` | to compute a job, in a copy of its own | `input: &[u8]` `-> Result<Vec<u8>, Error>` |
/// | `#[orewyn::job_done]` | when a job ended | `done: &Answer<Vec<u8>>` |
/// | `#[orewyn::data_packs_reloaded]` | when a reload of the data packs ended | `reply: &Answer<()>` |
/// | `#[orewyn::saved]` | when a save that the plugin asked for ended | `reply: &Answer<()>` |
/// | `#[orewyn::cluster_done]` | with the answer of a cluster call | `answer: &Answer<Plain>` |
/// | `#[orewyn::located]` | when a structure search ended | `reply: &Answer<Option<BlockPos>>` |
/// | `#[orewyn::pathed]` | with the paths that the plugin asked for | `reply: &Answer<Vec<PathAnswer>>` |
/// | `#[orewyn::sensed]` | with what mobs see | `reply: &Answer<Vec<SenseAnswer>>` |
/// | `#[orewyn::heard]` | with what the listeners heard | `heard: &[Heard]` |
/// | `#[orewyn::point_claimed]` | with the answer of a claim of a point of interest | `reply: &Answer<bool>` |
/// | `#[orewyn::points_found]` | with the points of interest | `reply: &Answer<Vec<BlockPos>>` |
/// | `#[orewyn::fetched_biomes]` | when a generator answered with biomes | `reply: &Answer<Vec<u32>>` |
/// | `#[orewyn::grew]` | after bone meal or a tree that it asked for | `reply: &Answer<bool>` |
/// | `#[orewyn::located_nearest]` | when a search for the nearest biome or point ended | `reply: &Answer<Option<Nearest>>` |
/// | `#[orewyn::data_read]` | with the data that the plugin asked for | `reply: &Answer<Vec<Tag>>` |
/// | `#[orewyn::item_slots_read]` | with the item slots that the plugin asked for | `reply: &Answer<ItemSlots>` |
/// | `#[orewyn::fetched]` | when the chunks of a fetch can be read | `reply: &Answer<Vec<bool>>` |
/// | `#[orewyn::save]` | to keep the state before a reload | `-> Result<Vec<u8>, Error>` |
/// | `#[orewyn::restore]` | to take the state after a reload | `from: &str, state: Vec<u8>` `-> Result<(), Error>` |
///
/// `save` and `restore` need the `stateful-world-plugin` world.
///
/// These handlers are for claimed blocks and need the `block-plugin` world. After `ctx` they all
/// take `level: &mut Level<'_>` and `at: BlockPos`.
///
/// | Attribute | The host calls the method | More arguments and result |
/// |---|---|---|
/// | `#[orewyn::random_tick]` | for a random tick | none |
/// | `#[orewyn::weather_tick]` | for a column of a weather tick, with `weather-ticks = true` | `falls: Falls` |
/// | `#[orewyn::minecart_tick]` | once in each tick for the minecarts of a world, with `minecarts = true` | `carts: &mut [Minecart]` |
/// | `#[orewyn::scheduled_tick]` | when a scheduled tick is due | none |
/// | `#[orewyn::neighbour_changed]` | when a neighbour changed, with the block that caused it | none |
/// | `#[orewyn::shape_changed]` | when the block takes its shape from a neighbour, with its side | none |
/// | `#[orewyn::block_entity_tick]` | in every game tick, for each claimed block entity near a player | none |
/// | `#[orewyn::visited]` | at a position that [`visit`](https://docs.rs/orewyn-sdk) asked for | none |
/// | `#[orewyn::entity_inside]` | when an entity is in the block | none |
/// | `#[orewyn::stepped_on]` | in each tick that a player or a mob is on the block | `who: &HitTarget, sneaking: bool` |
/// | `#[orewyn::fallen_on]` | when a player or a mob lands on the block | `who: &HitTarget, fallen: f64` |
/// | `#[orewyn::doused]` | when claimed powder snow puts out a burning player, mob or arrow | `who: &HitTarget, may_interact: bool` |
/// | `#[orewyn::placed]` | when the block was set | `old: BlockState` |
/// | `#[orewyn::removed]` | when the block is gone | `old: BlockState` |
/// | `#[orewyn::block_event]` | when a block event is due | `id: u8, param: u8` |
/// | `#[orewyn::bone_meal]` | when bone meal reaches the block | none `-> bool` |
/// | `#[orewyn::grow_tree]` | when a plugin asks for the tree of the block | none `-> bool` |
/// | `#[orewyn::moving_tick]` | in each tick of a moving block | none |
/// | `#[orewyn::use_block]` | when a player right-clicks the block | `used: BlockUse, item: &str` `-> Option<ItemCost>` |
/// | `#[orewyn::built]` | when a player or a dispenser sets a block with the claim `build` | `head: BlockState, player: Option<PlayerHandle>` `-> bool` |
/// | `#[orewyn::struck]` | when a projectile hits the block | `strike: &Strike` `-> StrikeOutcome` |
/// | `#[orewyn::lightning_struck]` | when a lightning bolt comes down on the block | none `-> bool` |
/// | `#[orewyn::dispensed]` | when a dispenser that faces the block gives out an item | `facing: u8, item: &str` `-> Option<Dispense>` |
/// | `#[orewyn::dispense_answered]` | after `level.ask_dispense` | `facing: u8, item: &str, answer: Option<Dispense>` |
/// | `#[orewyn::build_answered]` | after `level.ask_build` | `head: BlockState, taken: bool` |
/// | `#[orewyn::composted]` | when a hopper, a dropper or a plugin puts an item into the composter | `item: &str` `-> bool` |
/// | `#[orewyn::hold_use]` | when a player right-clicks the block, claim `held-use` | `used: BlockUse, item: &str` `-> u32` (ticks to hold) |
/// | `#[orewyn::held_use]` | in each tick that a player still holds | `held: HeldUse, item: &str` `-> u32` (wear) |
/// | `#[orewyn::held_use_ended]` | when a hold ended | `held: HeldUse, item: &str` |
/// | `#[orewyn::smelt]` | to ask what one input becomes | `input: &Item` `-> Option<Smelted>` |
/// | `#[orewyn::brew]` | to ask what the bottles become | `ingredient: &Item, bottles: &[Option<Item>; 3]` `-> Option<Brewed>` |
/// | `#[orewyn::enchant_offers]` | to ask for the buttons of an enchanting table | `player: PlayerHandle, item: &Item, seed: u32` `-> [Option<EnchantOffer>; 3]` |
/// | `#[orewyn::craft]` | to ask what a crafting grid makes that no recipe takes | `grid: &[Option<Item>]` `-> Option<recipe::Crafted>` |
/// | `#[orewyn::smith]` | to ask what a smithing table makes | `items: &[Option<Item>; 3]` `-> Option<Item>` |
/// | `#[orewyn::forge]` | to ask what an anvil makes | `forging: &Forging` `-> Option<Forged>` |
/// | `#[orewyn::grind]` | to ask what a grindstone makes | `items: &[Option<Item>; 2]` `-> Option<Ground>` |
/// | `#[orewyn::weave]` | to ask what a loom makes | `items: &[Option<Item>; 3], pattern: &str` `-> Option<Item>` |
/// | `#[orewyn::chart]` | to ask what a cartography table does | `items: &[Option<Item>; 2]` `-> Option<Charted>` |
/// | `#[orewyn::beacon]` | to ask what a beacon gives | `beacon: &Beacon, near: &[Nearby]` `-> Vec<Gift>` |
/// | `#[orewyn::conduit]` | to ask what a conduit gives | `frame: u8, near: &[Nearby]` `-> Vec<Gift>` |
/// | `#[orewyn::fill_loot]` | to ask what fills a container with a loot table | `fill: &ContainerFill` `-> Option<ContainerLoot>` |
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
