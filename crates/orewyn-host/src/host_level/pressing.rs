//! `level.entities-on`: the entities that press a block.

use orewyn_shared::world::behaviour::{Pressing, TouchBox};
use wasmtime::StoreContextMut;
use wasmtime::component::{ComponentType, Lift, LinkerInstance};

use super::{WitWorld, level};
use crate::plugin::host::ctx::Ctx;

/// The `pressing` that is counted.
#[derive(ComponentType, Lift, Clone, Copy)]
#[component(enum)]
#[repr(u8)]
#[expect(dead_code, reason = "lifted from what the guest passes")]
enum WitPressing {
    #[component(name = "all")]
    All,
    #[component(name = "living")]
    Living,
    #[component(name = "arrows")]
    Arrows,
    #[component(name = "minecarts")]
    Minecarts,
    #[component(name = "standing")]
    Standing,
}

impl From<WitPressing> for Pressing {
    fn from(which: WitPressing) -> Self {
        match which {
            WitPressing::All => Self::All,
            WitPressing::Living => Self::Living,
            WitPressing::Arrows => Self::Arrows,
            WitPressing::Minecarts => Self::Minecarts,
            WitPressing::Standing => Self::Standing,
        }
    }
}

type Corner = (f64, f64, f64);

/// Defines `level.entities-on`.
pub(super) fn link(def: &mut LinkerInstance<'_, Ctx>, function: &str) -> wasmtime::Result<()> {
    def.func_wrap(
        function,
        |store: StoreContextMut<'_, Ctx>,
         (target, at, which, min, max): (WitWorld, u64, WitPressing, Corner, Corner)|
         -> wasmtime::Result<(Result<u32, String>,)> {
            let area = TouchBox {
                min: min.into(),
                max: max.into(),
            };
            let count = level(&store, |l| {
                l.entities_on(target.into(), at, area, which.into())
            });
            Ok((count,))
        },
    )
}
