//! The functions of `host:blocks/level` that stop a change at the plugin's own hooks
//! ([ADR-3572](../../../../docs/adr/ADR-3572-a-plugin-runs-its-own-hooks-inside-a-set.md)).

use wasmtime::StoreContextMut;
use wasmtime::component::{ComponentType, LinkerInstance, Lower};

use super::{Unit, WitWorld, level};
use crate::kernel::Reaction;
use crate::plugin::BlockHook;
use crate::plugin::host::ctx::Ctx;

#[derive(ComponentType, Lower, Clone, Copy)]
#[component(enum)]
#[repr(u8)]
enum Kind {
    #[component(name = "neighbour-changed")]
    Neighbour,
    #[component(name = "shape-changed")]
    Shape,
    #[component(name = "placed")]
    Placed,
    #[component(name = "removed")]
    Removed,
}

#[derive(ComponentType, Lower)]
#[component(record)]
struct WitReaction {
    #[component(name = "kind")]
    kind: Kind,
    #[component(name = "at")]
    at: u64,
    #[component(name = "data")]
    data: u32,
}

#[derive(ComponentType, Lower)]
#[component(record)]
struct Step {
    #[component(name = "outdated")]
    outdated: Vec<u64>,
    #[component(name = "next")]
    next: Option<WitReaction>,
}

/// The reaction as the plugin gets it. Only these four hooks stop a change.
fn wit((hook, at, data): Reaction) -> Result<WitReaction, String> {
    let kind = match hook {
        BlockHook::NeighbourChange => Kind::Neighbour,
        BlockHook::Shape => Kind::Shape,
        BlockHook::Placing => Kind::Placed,
        BlockHook::Removing => Kind::Removed,
        _ => return Err("this hook stops no change".to_owned()),
    };
    let data = u32::try_from(data).map_err(|e| format!("the word of the hook: {e}"))?;
    Ok(WitReaction { kind, at, data })
}

/// Defines one function of the contract.
pub(super) fn link(def: &mut LinkerInstance<'_, Ctx>, function: &str) -> wasmtime::Result<()> {
    match function {
        "hold-reactions" => def.func_wrap(
            function,
            |store: StoreContextMut<'_, Ctx>, (target,): (WitWorld,)| -> wasmtime::Result<Unit> {
                Ok((level(&store, |l| l.hold_reactions(target.into())),))
            },
        ),
        _ => def.func_wrap(
            function,
            |store: StoreContextMut<'_, Ctx>,
             (target,): (WitWorld,)|
             -> wasmtime::Result<(Result<Step, String>,)> {
                let step = level(&store, |l| {
                    let (outdated, next) = l.next_reaction(target.into())?;
                    let next = next.map(wit).transpose()?;
                    Ok(Step { outdated, next })
                });
                Ok((step,))
            },
        ),
    }
}
