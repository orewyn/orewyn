//! The host contract `host:blocks/level`: the blocks of the world that a claim call is for
//! ([ADR-0561](../../../../docs/adr/ADR-0561-plugins-give-blocks-their-behaviour.md)). Typed
//! calls, so that a section moves as words.

use crate::kernel::Level;
use crate::plugin::contracts::Handle;
use orewyn_shared::world::ticks::Cause;
use wasmtime::StoreContextMut;
use wasmtime::component::{ComponentType, Lift, LinkerInstance, Lower};

use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api::bad;

/// The functions of the contract.
pub(crate) const FUNCTIONS: &[&str] = &[
    "section", "set", "change", "destroy", "schedule", "event", "effect",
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

/// The `cause` of a change.
#[derive(ComponentType, Lift, Clone, Copy)]
#[component(enum)]
#[repr(u8)]
#[allow(dead_code, reason = "lifted from what the guest passes")]
enum WitCause {
    #[component(name = "grow")]
    Grow,
    #[component(name = "spread")]
    Spread,
    #[component(name = "burn")]
    Burn,
    #[component(name = "ignite")]
    Ignite,
    #[component(name = "fade")]
    Fade,
    #[component(name = "form")]
    Form,
    #[component(name = "decay")]
    Decay,
}

impl From<WitCause> for Cause {
    fn from(cause: WitCause) -> Self {
        match cause {
            WitCause::Grow => Self::Grow,
            WitCause::Spread => Self::Spread,
            WitCause::Burn => Self::Burn,
            WitCause::Ignite => Self::Ignite,
            WitCause::Fade => Self::Fade,
            WitCause::Form => Self::Form,
            WitCause::Decay => Self::Decay,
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

fn level<'a>(store: &'a mut StoreContextMut<'_, Ctx>) -> Result<&'a mut Level, String> {
    store
        .data_mut()
        .level
        .as_deref_mut()
        .ok_or_else(|| "blocks are read and set only while the host calls a claim".to_owned())
}

type SectionAnswer = (Result<Option<SectionData>, String>,);

type Unit = (Result<(), String>,);

/// Defines one function of the contract.
pub(crate) fn link(def: &mut LinkerInstance<'_, Ctx>, function: &str) -> wasmtime::Result<()> {
    match function {
        "section" => def.func_wrap(
            function,
            |mut store: StoreContextMut<'_, Ctx>,
             (target, at, version): (WitWorld, u64, u64)|
             -> wasmtime::Result<SectionAnswer> {
                let found = level(&mut store).and_then(|l| l.section(target.into(), at, version));
                let data = |(version, states)| SectionData { version, states };
                Ok((found.map(|f| f.map(data)),))
            },
        ),
        "set" => def.func_wrap(
            function,
            |mut store: StoreContextMut<'_, Ctx>,
             (target, at, state, updates): (WitWorld, u64, u32, u32)|
             -> wasmtime::Result<(Result<Vec<u64>, String>,)> {
                let set = level(&mut store).and_then(|l| l.set(target.into(), at, state, updates));
                Ok((set,))
            },
        ),
        "change" => def.func_wrap(
            function,
            |mut store: StoreContextMut<'_, Ctx>,
             (target, from, cause, blocks): (WitWorld, u64, WitCause, Vec<(u64, u32)>)|
             -> wasmtime::Result<(Result<Option<Vec<u64>>, String>,)> {
                let done = level(&mut store)
                    .and_then(|l| l.change(target.into(), from, cause.into(), &blocks));
                Ok((done,))
            },
        ),
        "destroy" => def.func_wrap(
            function,
            |mut store: StoreContextMut<'_, Ctx>,
             (target, at): (WitWorld, u64)|
             -> wasmtime::Result<(Result<Vec<u64>, String>,)> {
                Ok((level(&mut store).and_then(|l| l.destroy(target.into(), at)),))
            },
        ),
        "schedule" => def.func_wrap(
            function,
            |mut store: StoreContextMut<'_, Ctx>,
             (target, at, delay, priority): (WitWorld, u64, u32, i32)|
             -> wasmtime::Result<Unit> {
                let done =
                    level(&mut store).and_then(|l| l.schedule(target.into(), at, delay, priority));
                Ok((done,))
            },
        ),
        "event" => def.func_wrap(
            function,
            |mut store: StoreContextMut<'_, Ctx>,
             (target, at, id, param): (WitWorld, u64, u8, u8)|
             -> wasmtime::Result<Unit> {
                Ok((level(&mut store).and_then(|l| l.event(target.into(), at, id, param)),))
            },
        ),
        "effect" => def.func_wrap(
            function,
            |mut store: StoreContextMut<'_, Ctx>,
             (target, at, event, data): (WitWorld, u64, i32, i32)|
             -> wasmtime::Result<Unit> {
                Ok((level(&mut store).and_then(|l| l.effect(target.into(), at, event, data)),))
            },
        ),
        other => Err(bad(other).into()),
    }
}
