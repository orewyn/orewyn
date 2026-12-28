//! The host contract `host:blocks/level`: the blocks of the world that a claim call is for
//! ([ADR-0561](../../../../docs/adr/ADR-0561-plugins-give-blocks-their-behaviour.md)). Typed
//! calls, so that a section moves as words.

use crate::kernel::Level;
use crate::plugin::contracts::Handle;
use wasmtime::StoreContextMut;
use wasmtime::component::{ComponentType, Lift, LinkerInstance, Lower};

mod moves;

use crate::plugin::host::ctx::Ctx;

/// The functions of the contract.
pub(crate) const FUNCTIONS: &[&str] = &[
    "section",
    "set",
    "destroy",
    "schedule",
    "event",
    "effect",
    "update-neighbours",
    "notify",
    "shape-update",
    "shaped",
    "drop-resources",
    "block-entity",
    "set-block-entity",
    "show-event",
    "get-moving",
    "set-moving",
    "remove-moving",
    "push-entities",
];

/// The version of the contract.
pub(crate) const VERSION: &str = "0.2.0";

/// A `world-handle`.
#[derive(ComponentType, Lift, Lower, Clone, Copy)]
#[component(record)]
pub(crate) struct WitWorld {
    #[component(name = "slot")]
    pub slot: u32,
    #[component(name = "generation")]
    pub generation: u32,
}

impl From<WitWorld> for Handle {
    fn from(w: WitWorld) -> Self {
        Self {
            slot: w.slot,
            generation: w.generation,
        }
    }
}

impl From<Handle> for WitWorld {
    fn from(h: Handle) -> Self {
        Self {
            slot: h.slot,
            generation: h.generation,
        }
    }
}

#[derive(ComponentType, Lower)]
#[component(record)]
struct SectionData {
    #[component(name = "version")]
    version: u64,
    #[component(name = "states")]
    states: Vec<u64>,
}

/// Does `use_it` with the blocks of the call. The tick takes them back when the call is over
/// for it, and then every use fails.
fn level<T>(
    store: &StoreContextMut<'_, Ctx>,
    use_it: impl FnOnce(&mut Level) -> Result<T, String>,
) -> Result<T, String> {
    store
        .data()
        .level
        .as_ref()
        .ok_or_else(|| "blocks are read and set only while the host calls a claim".to_owned())?
        .with(use_it)
}

type SectionAnswer = (Result<Option<SectionData>, String>,);

type Unit = (Result<(), String>,);

/// Defines one function of the contract.
pub(crate) fn link(def: &mut LinkerInstance<'_, Ctx>, function: &str) -> wasmtime::Result<()> {
    match function {
        "section" => def.func_wrap(
            function,
            |store: StoreContextMut<'_, Ctx>,
             (target, at, version): (WitWorld, u64, u64)|
             -> wasmtime::Result<SectionAnswer> {
                let found = level(&store, |l| l.section(target.into(), at, version));
                let data = |(version, states)| SectionData { version, states };
                Ok((found.map(|f| f.map(data)),))
            },
        ),
        "set" => def.func_wrap(
            function,
            |store: StoreContextMut<'_, Ctx>,
             (target, at, state, updates): (WitWorld, u64, u32, u32)|
             -> wasmtime::Result<(Result<Vec<u64>, String>,)> {
                let set = level(&store, |l| l.set(target.into(), at, state, updates));
                Ok((set,))
            },
        ),
        "destroy" => def.func_wrap(
            function,
            |store: StoreContextMut<'_, Ctx>,
             (target, at): (WitWorld, u64)|
             -> wasmtime::Result<(Result<Vec<u64>, String>,)> {
                Ok((level(&store, |l| l.destroy(target.into(), at)),))
            },
        ),
        "schedule" => def.func_wrap(
            function,
            |store: StoreContextMut<'_, Ctx>,
             (target, at, delay, priority): (WitWorld, u64, u32, i32)|
             -> wasmtime::Result<Unit> {
                let done = level(&store, |l| l.schedule(target.into(), at, delay, priority));
                Ok((done,))
            },
        ),
        "event" => def.func_wrap(
            function,
            |store: StoreContextMut<'_, Ctx>,
             (target, at, id, param): (WitWorld, u64, u8, u8)|
             -> wasmtime::Result<Unit> {
                Ok((level(&store, |l| l.event(target.into(), at, id, param)),))
            },
        ),
        "effect" => def.func_wrap(
            function,
            |store: StoreContextMut<'_, Ctx>,
             (target, at, event, data): (WitWorld, u64, i32, i32)|
             -> wasmtime::Result<Unit> {
                Ok((level(&store, |l| l.effect(target.into(), at, event, data)),))
            },
        ),
        other => moves::link(def, other),
    }
}
