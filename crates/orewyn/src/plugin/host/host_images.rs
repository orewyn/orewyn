//! The host contract `host:images/render`: checks a view, takes the chunks it sees and hands
//! both to the render thread.

use std::sync::Arc;

use crate::kernel::{Job, Sender, Worlds};
use crate::model::HostReply;
use crate::plugin::contracts::{ContractError, Value};
use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::images::{Projection, VIEW_BYTES, View};
use wasmtime::component::LinkerInstance;

use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::render::Picture;
use crate::plugin::host::services::HostServices;

/// Defines `render` for one plugin.
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    services: &Arc<HostServices>,
    worlds: &Arc<Worlds>,
) -> wasmtime::Result<()> {
    let (services, worlds) = (Arc::clone(services), Arc::clone(worlds));
    crate::plugin::host::later::link(def, function, "render a picture", move |data, args| {
        render(&services, &worlds, data, args)
    })
}

fn render(
    services: &HostServices,
    worlds: &Worlds,
    data: &Ctx,
    args: &[Value],
) -> Result<Value, ContractError> {
    let [Value::Handle(world), Value::Bytes(view)] = args else {
        return Err(bad("render"));
    };
    let caller = &data.caller;
    crate::plugin::host::host_api::outside_region(worlds, caller, args)?;
    let view = View::decode(view).ok_or_else(|| failed(format!("a view is {VIEW_BYTES} bytes")))?;
    view.check().map_err(failed)?;
    let (low, high) = reach(&view);
    let scene = worlds.scene(*world, low, high).map_err(failed)?;
    let ticket = worlds
        .open_job(
            &Sender {
                plugin: &caller.plugin,
                world: caller.world.as_deref(),
                region: caller.region,
            },
            Job::Render,
        )
        .map_err(failed)?;
    let picture = Picture {
        scene,
        view,
        reply: HostReply {
            plugin: caller.plugin.clone(),
            world: caller.world.clone().unwrap_or_default(),
            region: caller.region,
            ticket,
            bytes: Vec::new(),
        },
    };
    services.images.submit(picture).map_err(|e| {
        worlds.end_job(&caller.plugin, Job::Render);
        failed(e)
    })?;
    Ok(Value::U64(ticket))
}

/// The chunks that a ray of the view can reach: the square around the camera that holds its
/// distance, and for an orthographic camera the size of its picture too.
fn reach(view: &View) -> (ChunkPos, ChunkPos) {
    let beside = match view.projection {
        Projection::Perspective(_) => 0.0,
        Projection::Orthographic(span) => {
            let aspect = f64::from(view.width) / f64::from(view.height);
            f64::from(span) / 2.0 * aspect.hypot(1.0)
        }
    };
    // An orthographic picture can be 1024 times as wide as it is high.
    let radius = (f64::from(view.distance) + beside).min(1024.0);
    let [x, _, z] = view.position;
    #[allow(
        clippy::cast_possible_truncation,
        reason = "the position is inside the world border"
    )]
    let chunk = |x: f64, z: f64| ChunkPos::of_block(x.floor() as i32, z.floor() as i32);
    (chunk(x - radius, z - radius), chunk(x + radius, z + radius))
}
