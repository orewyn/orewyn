//! The runtime: the one copy of the plugin in this component, and the
//! functions that the macro-written exports call. Not for plugin code.

use alloc::boxed::Box;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::any::Any;

use orewyn_shared::guest::state::Single;

use crate::ctx::Ctx;
use crate::events::convert::{raised, raw_reaction, world_event};
use crate::events::outward::decision_out;
use crate::hooks::StateHooks;
use crate::plugin::{Handlers, Plugin};
use crate::world::orewyn::plugin::types as t;

#[cfg(orewyn_blocks)]
pub mod blocks;
mod instance;
mod job;
mod messages;
mod queries;
#[cfg(orewyn_stateful)]
pub mod saved;
#[cfg(orewyn_blocks)]
pub mod station;

pub use instance::Instance;

/// What the macro knows about one plugin of the crate.
pub struct PluginDef {
    /// The plugin ID.
    pub id: &'static str,
    /// Makes a plugin of this type.
    pub make: fn() -> Box<dyn Instance>,
    /// The components of the manifest's queries.
    pub reads: &'static [&'static str],
    /// The contracts that the manifest requires or lists as optional.
    pub contracts: &'static [&'static str],
    /// Whether it has a tick system.
    pub ticks: bool,
}

impl PluginDef {
    /// The definition of plugin type `P`.
    #[must_use]
    pub const fn of<P>(reads: &'static [&'static str], contracts: &'static [&'static str]) -> Self
    where
        P: Plugin + Handlers + StateHooks,
    {
        Self {
            id: P::ID,
            make: || Box::new(P::default()),
            reads,
            contracts,
            ticks: P::TICKS,
        }
    }
}

/// The copy, and the context of its calls.
#[derive(Default)]
pub struct Slot {
    pub(crate) instance: Option<Box<dyn Instance>>,
    pub(crate) ctx: Option<Ctx>,
}

pub(crate) static SLOT: Single<Slot> = Single::new();

impl Slot {
    pub(crate) fn parts(&mut self) -> Result<(&mut dyn Instance, &mut Ctx), String> {
        let ctx = self.ctx.get_or_insert_with(Ctx::new);
        // Every call of the plugin comes through here.
        #[cfg(orewyn_worlds)]
        ctx.sections.clear();
        let inst = self
            .instance
            .as_deref_mut()
            .ok_or_else(|| String::from("the plugin has not been initialised"))?;
        Ok((inst, ctx))
    }
}

/// `init` of the entry point.
///
/// # Errors
///
/// When the crate has no plugin with this ID.
pub fn init(defs: &[PluginDef], id: &str) -> Result<t::Requirements, String> {
    let def = defs
        .iter()
        .find(|d| d.id == id)
        .ok_or_else(|| alloc::format!("this package has no plugin `{id}`"))?;
    SLOT.with(Slot::default, |s| {
        s.instance = Some((def.make)());
        s.ctx = Some(Ctx::new());
    });
    let own = |l: &[&str]| l.iter().map(|s| (*s).to_string()).collect();
    Ok(t::Requirements {
        reads: own(def.reads),
        contracts: own(def.contracts),
        ticks: def.ticks,
    })
}

/// `start` of the entry point.
///
/// # Errors
///
/// The plugin's own error.
pub fn start() -> Result<(), String> {
    SLOT.with(Slot::default, |s| {
        let (inst, ctx) = s.parts()?;
        inst.start(ctx).map_err(|e| e.to_string())
    })
}

/// `tick` of the entry point.
///
/// # Errors
///
/// The plugin's own error.
pub fn tick(input: t::TickInput) -> Result<t::TickOutput, String> {
    SLOT.with(Slot::default, |s| {
        let (inst, ctx) = s.parts()?;
        ctx.tick = input.tick;
        if let Some(output) = job::run_if_asked(inst, ctx, &input.messages) {
            return Ok(output);
        }
        queries::update(ctx, input.queries);
        let decided = if input.decide.is_empty() {
            run_systems(inst, ctx, input.events, input.messages, input.react);
            hear_tick(inst, ctx, input.ticked);
            Vec::new()
        } else {
            decide(inst, ctx, input.decide)
        };
        Ok(t::TickOutput {
            decided,
            verdict: None,
        })
    })
}

fn run_systems(
    inst: &mut dyn Instance,
    ctx: &mut Ctx,
    events: Vec<t::WorldEvent>,
    messages: Vec<t::Message>,
    reactions: Vec<t::Reaction>,
) {
    for e in events.into_iter().filter_map(world_event) {
        inst.world_event(ctx, &e);
    }
    for m in messages {
        messages::route(inst, ctx, &m);
    }
    for r in reactions {
        ctx.arrival = arrival(&r.body);
        inst.react(ctx, &raw_reaction(r));
    }
    ctx.arrival = None;
}

/// `orewyn:instance/tick`, after all else that the call brings.
fn hear_tick(inst: &mut dyn Instance, ctx: &mut Ctx, ticked: Option<u32>) {
    let Some(ticks) = ticked else {
        return;
    };
    ctx.elapsed = ticks;
    inst.tick(ctx);
    ctx.elapsed = 0;
}

/// The arrival of the client message behind an event.
fn arrival(body: &t::Body) -> Option<core::time::Duration> {
    match body {
        t::Body::Client(c) => c
            .arrival
            .map(u64::from)
            .map(core::time::Duration::from_micros),
        _ => None,
    }
}

fn decide(
    inst: &mut dyn Instance,
    ctx: &mut Ctx,
    batches: Vec<t::Batch>,
) -> Vec<t::BatchDecisions> {
    let decided = batches
        .into_iter()
        // No handler for the event leaves the batch out, which the host tells from an answer
        // with no decision.
        .filter_map(|batch| {
            let items = batch
                .items
                .into_iter()
                .map(|item| {
                    ctx.event_id = item.id;
                    ctx.event_world = item.world_name;
                    ctx.arrival = arrival(&item.body);
                    let ev = raised(&batch.event, item.body);
                    let decisions = inst.decide(ctx, &ev)?;
                    Some(t::ItemDecisions {
                        decisions: decisions.into_iter().map(decision_out).collect(),
                    })
                })
                .collect::<Option<Vec<_>>>()?;
            Some(t::BatchDecisions {
                event: batch.event,
                items,
            })
        })
        .collect();
    // No later call is for one of these events.
    ctx.arrival = None;
    decided
}

/// Runs `f` on the plugin of type `P` and the context. For the macros that
/// write the exports of a contract that the plugin provides.
///
/// # Errors
///
/// When the copy is not a `P`.
pub fn with_plugin<P: Any, R>(f: impl FnOnce(&mut P, &mut Ctx) -> R) -> Result<R, String> {
    SLOT.with(Slot::default, |s| {
        let (inst, ctx) = s.parts()?;
        let plugin = inst
            .as_any()
            .downcast_mut::<P>()
            .ok_or_else(|| String::from("the copy is a different plugin"))?;
        Ok(f(plugin, ctx))
    })
}
