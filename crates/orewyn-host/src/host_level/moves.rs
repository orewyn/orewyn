//! The functions of `host:blocks/level` that move blocks over ticks
//! ([ADR-0785](../../../../docs/adr/ADR-0785-plugins-move-blocks-over-ticks.md)).

use wasmtime::StoreContextMut;
use wasmtime::component::{ComponentType, Lift, LinkerInstance, Lower};

use super::{WitWorld, level};
use crate::kernel::{Level, MobTool, Travelling, side_of};
use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api::bad;
use orewyn_shared::world::behaviour::Moving;

/// A `moving` record.
#[derive(ComponentType, Lift, Lower)]
#[component(record)]
struct WitMoving {
    #[component(name = "state")]
    state: u32,
    #[component(name = "facing")]
    facing: u8,
    #[component(name = "extending")]
    extending: bool,
    #[component(name = "source")]
    source: bool,
    #[component(name = "progress")]
    progress: f32,
    #[component(name = "previous")]
    previous: f32,
    #[component(name = "ticked")]
    ticked: u64,
    #[component(name = "block-entity")]
    block_entity: Option<Vec<u8>>,
}

impl From<Travelling> for WitMoving {
    fn from(t: Travelling) -> Self {
        let m = t.moving;
        Self {
            state: m.state,
            facing: m.facing as u8,
            extending: m.extending,
            source: m.source,
            progress: m.progress,
            previous: m.previous,
            ticked: m.ticked,
            block_entity: t.block_entity,
        }
    }
}

impl WitMoving {
    fn travelling(self) -> Result<Travelling, String> {
        let moving = Moving {
            state: self.state,
            facing: side_of(self.facing)?,
            extending: self.extending,
            source: self.source,
            progress: self.progress,
            previous: self.previous,
            ticked: self.ticked,
        };
        Ok(Travelling {
            moving,
            block_entity: self.block_entity,
        })
    }
}

/// Defines one function of the contract on the level of the call.
fn call<P, R>(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    run: impl Fn(&mut Level, P) -> Result<R, String> + Send + Sync + 'static,
) -> wasmtime::Result<()>
where
    P: wasmtime::component::ComponentNamedList + Lift + 'static,
    (Result<R, String>,): wasmtime::component::ComponentNamedList + Lower + 'static,
    R: 'static,
{
    def.func_wrap(
        function,
        move |store: StoreContextMut<'_, Ctx>, params: P| Ok((level(&store, |l| run(l, params)),)),
    )
}

/// Defines one function of the contract.
pub(super) fn link(def: &mut LinkerInstance<'_, Ctx>, function: &str) -> wasmtime::Result<()> {
    match function {
        "update-neighbours" => call(
            def,
            function,
            |l, (w, at, source, except): (WitWorld, u64, u32, Option<u8>)| {
                l.update_neighbours(w.into(), at, source, except)
            },
        ),
        "notify" => call(def, function, |l, (w, at, source): (WitWorld, u64, u32)| {
            l.notify(w.into(), at, source)
        }),
        "shape-update" => call(def, function, |l, (w, at, side): (WitWorld, u64, u8)| {
            l.shape_update(w.into(), at, side)
        }),
        "shaped" => call(def, function, |l, (w, at, state): (WitWorld, u64, u32)| {
            l.shaped(w.into(), at, state)
        }),
        "drop-resources" => call(def, function, |l, (w, at, state): (WitWorld, u64, u32)| {
            l.drop_resources(w.into(), at, state)
        }),
        "block-entity" => call(def, function, |l, (w, at): (WitWorld, u64)| {
            l.block_entity(w.into(), at)
        }),
        "set-block-entity" => call(
            def,
            function,
            |l, (w, at, nbt): (WitWorld, u64, Vec<u8>)| l.set_block_entity(w.into(), at, &nbt),
        ),
        "show-event" => call(
            def,
            function,
            |l, (w, at, state, id, param): (WitWorld, u64, u32, u8, u8)| {
                l.show_event(w.into(), at, state, (id, param))
            },
        ),
        "can-move" => call(
            def,
            function,
            |l, (w, at, id, param, to): (WitWorld, u64, u8, u8, u64)| {
                l.can_move(w.into(), at, (id, param), to)
            },
        ),
        "can-change" => call(def, function, |l, (w, at): (WitWorld, u64)| {
            l.can_change(w.into(), at)
        }),
        "ask-dispense" => call(
            def,
            function,
            |l, (w, at, facing, item): (WitWorld, u64, u8, String)| {
                l.ask_dispense(w.into(), at, facing, item)
            },
        ),
        "ask-build" => call(def, function, |l, (w, at, head): (WitWorld, u64, u32)| {
            l.ask_build(w.into(), at, head)
        }),
        "ask-mob-tool" => call(def, function, |l, (w, at, brush): (WitWorld, u64, bool)| {
            let tool = if brush {
                MobTool::Brush
            } else {
                MobTool::Shears
            };
            l.ask_mob_tool(w.into(), at, tool)
        }),
        other => link_moving(def, other),
    }
}

/// Defines one function of a moving block.
fn link_moving(def: &mut LinkerInstance<'_, Ctx>, function: &str) -> wasmtime::Result<()> {
    match function {
        "get-moving" => call(def, function, |l, (w, at): (WitWorld, u64)| {
            l.moving(w.into(), at)
                .map(|found| found.map(WitMoving::from))
        }),
        "set-moving" => call(
            def,
            function,
            |l, (w, at, block): (WitWorld, u64, WitMoving)| {
                l.set_moving(w.into(), at, &block.travelling()?)
            },
        ),
        "remove-moving" => call(def, function, |l, (w, at): (WitWorld, u64)| {
            l.remove_moving(w.into(), at)
        }),
        "push-entities" => call(
            def,
            function,
            |l, (w, at, block, progress): (WitWorld, u64, WitMoving, f32)| {
                let block = block.travelling()?;
                l.push_entities(w.into(), at, block.moving, progress)
            },
        ),
        other => Err(bad(other).into()),
    }
}
