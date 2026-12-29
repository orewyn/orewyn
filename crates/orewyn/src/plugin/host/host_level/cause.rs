//! `level.change`: a change of blocks for a cause.

use orewyn_shared::world::ticks::Cause;
use wasmtime::StoreContextMut;
use wasmtime::component::{ComponentType, Lift, LinkerInstance};

use super::{WitWorld, level};
use crate::plugin::host::ctx::Ctx;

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

/// Defines `level.change`.
pub(super) fn link(def: &mut LinkerInstance<'_, Ctx>, function: &str) -> wasmtime::Result<()> {
    def.func_wrap(
        function,
        |store: StoreContextMut<'_, Ctx>,
         (target, from, cause, blocks): (WitWorld, u64, WitCause, Vec<(u64, u32)>)|
         -> wasmtime::Result<(Result<Option<Vec<u64>>, String>,)> {
            let done = level(&store, |l| {
                l.change(target.into(), from, cause.into(), &blocks)
            });
            Ok((done,))
        },
    )
}
