//! The runtime: the one copy of the plugin in this component, and the
//! functions that the macro-written exports call. Not for plugin code.

use alloc::boxed::Box;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::any::Any;

use orewyn_shared::guest::state::Single;

use crate::ctx::Ctx;
use crate::events::convert::{decision_out, raised, raw_reaction, world_event};
use crate::hooks::{RegionHooks, StateHooks};
use crate::messages::Message;
use crate::plugin::{Handlers, Plugin};
use crate::scope::Scope;
use crate::world::orewyn::plugin::types as t;

mod instance;
mod job;
mod queries;
#[cfg(orewyn_scoped)]
pub mod scoped;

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
}

impl PluginDef {
    /// The definition of plugin type `P`.
    #[must_use]
    pub const fn of<P>(reads: &'static [&'static str], contracts: &'static [&'static str]) -> Self
    where
        P: Plugin + Handlers + StateHooks + RegionHooks,
    {
        Self {
            id: P::ID,
            make: || Box::new(P::default()),
            reads,
            contracts,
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
    })
}

/// `start` of the entry point.
///
/// # Errors
///
/// The plugin's own error.
pub fn start(context: t::ScopeContext) -> Result<(), String> {
    SLOT.with(Slot::default, |s| {
        let (inst, ctx) = s.parts()?;
        ctx.scope = Scope::from_wit(context);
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
        ctx.commands.clear();
        ctx.writes.clear();
        if let Some(output) = job::run_if_asked(inst, ctx, &input.messages) {
            return Ok(output);
        }
        queries::update(ctx, input.queries);
        ctx.messages = input
            .messages
            .into_iter()
            .map(|m| Message {
                from_world: m.from_world,
                from_region: m.from_region,
                seq: m.seq,
                payload: m.payload,
            })
            .collect();
        let decided = if input.decide.is_empty() {
            run_systems(inst, ctx, input.events, input.react);
            Vec::new()
        } else {
            decide(inst, ctx, input.decide)
        };
        Ok(t::TickOutput {
            writes: core::mem::take(&mut ctx.writes),
            commands: core::mem::take(&mut ctx.commands),
            decided,
            verdict: None,
        })
    })
}

fn run_systems(
    inst: &mut dyn Instance,
    ctx: &mut Ctx,
    events: Vec<t::WorldEvent>,
    reactions: Vec<t::Reaction>,
) {
    for e in events.into_iter().filter_map(world_event) {
        inst.world_event(ctx, &e);
    }
    for m in core::mem::take(&mut ctx.messages) {
        if m.from_world == crate::db::SENDER {
            inst.database(ctx, &crate::db::reply(m.seq, &m.payload));
        } else if m.from_world == crate::schedule::SENDER {
            if let Ok(name) = core::str::from_utf8(&m.payload) {
                inst.timer(ctx, name);
            }
        } else if m.from_world == crate::structures::SENDER {
            inst.located(ctx, &crate::structures::reply(m.seq, &m.payload));
        } else if m.from_world == crate::paths::SENDER {
            if let Some(reply) = crate::paths::reply(m.seq, &m.payload) {
                inst.pathed(ctx, &reply);
            }
        } else if m.from_world == crate::sensors::SENDER {
            if let Some(reply) = crate::sensors::reply(m.seq, &m.payload) {
                inst.sensed(ctx, &reply);
            }
        } else if m.from_world == crate::settings::SENDER {
            inst.settings_changed(ctx, &crate::settings::changed(&m.payload));
        } else if m.from_world == crate::profiles::SENDER {
            inst.profiled(ctx, &crate::profiles::reply(m.seq, &m.payload));
        } else if m.from_world == crate::jobs::SENDER {
            inst.job_done(ctx, &crate::jobs::done(m.seq, &m.payload));
        } else if m.from_world == crate::images::SENDER {
            inst.rendered(ctx, &crate::images::reply(m.seq, &m.payload));
        } else if m.from_world == crate::http::REPLY_SENDER {
            inst.http_reply(ctx, &crate::http::reply(m.seq, &m.payload));
        } else if m.from_world == crate::http::SENDER {
            if let Some(request) = crate::http::incoming(m.seq, &m.payload) {
                inst.http(ctx, &request);
            }
        } else if m.from_world == crate::blocks::WRITER {
            #[cfg(orewyn_worlds)]
            if let Some(advance) = ctx.advance_builds {
                advance(ctx);
            }
        } else if m.from_world == crate::blocks::SENDER {
            inst.fetched(ctx, &crate::blocks::reply(m.seq, &m.payload));
        } else {
            inst.message(ctx, &m);
        }
    }
    for r in reactions {
        inst.react(ctx, &raw_reaction(r));
    }
    inst.tick(ctx);
}

fn decide(
    inst: &mut dyn Instance,
    ctx: &mut Ctx,
    batches: Vec<t::Batch>,
) -> Vec<t::BatchDecisions> {
    batches
        .into_iter()
        .map(|batch| {
            let items = batch
                .items
                .into_iter()
                .map(|item| {
                    ctx.event_id = item.id;
                    ctx.event_world = item.world_name;
                    let ev = raised(&batch.event, item.body);
                    let decisions = inst.decide(ctx, &ev).unwrap_or_default();
                    t::ItemDecisions {
                        decisions: decisions.into_iter().map(decision_out).collect(),
                    }
                })
                .collect();
            t::BatchDecisions {
                event: batch.event,
                items,
            }
        })
        .collect()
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
