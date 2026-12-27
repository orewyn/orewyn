//! Rendering pictures of a world (`host:images/render`). Needs the permission
//! `host:images/render` and a world-aware plugin world.
//!
//! A picture can cost seconds, so it is drawn beside the tick. The call returns a
//! [`Ticket`], and the PNG file arrives in a later tick at `#[orewyn::rendered]`. A plugin has
//! at most 2 renders open. The picture shows the loaded chunks as the call was made, each block
//! a cube of one colour. What is not loaded shows as sky.
//!
//! ```
//! use orewyn::prelude::*;
//! use orewyn::images::{Rendered, View};
//!
//! fn map(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
//!     // Straight down, 128 blocks high, over everything below y 70.
//!     let view = View::orthographic([0.0, 200.0, 0.0], 128.0)
//!         .looking(180.0, 90.0)
//!         .size(512, 512)
//!         .cut_above(70);
//!     ctx.render_image(world, &view)?;
//!     Ok(())
//! }
//!
//! fn drawn(ctx: &mut Ctx, reply: &Rendered) {
//!     if let Ok(png) = &reply.result {
//!         ctx.info(format!("render {}: {} bytes", reply.ticket.0, png.len()));
//!     }
//! }
//! # let _ = (map, drawn);
//! ```

use alloc::vec::Vec;

use orewyn_shared::world::images::{MAX_DISTANCE, Projection, decode_rendered};

use crate::Vec3;
pub use crate::db::Ticket;
use crate::error::Error;

pub(crate) const SENDER: &str = "host:images";

/// The camera and the size of one picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View(orewyn_shared::world::images::View);

impl View {
    fn new(position: Vec3, projection: Projection) -> Self {
        Self(orewyn_shared::world::images::View {
            position: position.into(),
            yaw: 0.0,
            pitch: 0.0,
            projection,
            distance: MAX_DISTANCE,
            width: 256,
            height: 256,
            cut: i32::MAX,
        })
    }

    /// A camera at a point, as the eyes of a player: `fov` is the vertical field of view in
    /// degrees, 10 to 120. It looks south and level until [`View::looking`], and draws 256 by
    /// 256 pixels until [`View::size`].
    #[must_use]
    pub fn perspective(position: impl Into<Vec3>, fov: f32) -> Self {
        let position: Vec3 = position.into();
        Self::new(position, Projection::Perspective(fov))
    }

    /// A camera without perspective, as for a map or an isometric view: the picture is
    /// `height` blocks high, 1 to 512, around `position`.
    #[must_use]
    pub fn orthographic(position: impl Into<Vec3>, height: f32) -> Self {
        let position: Vec3 = position.into();
        Self::new(position, Projection::Orthographic(height))
    }

    /// The angles of the camera, as a player's: yaw 0 looks south and 90 west, pitch 90
    /// looks down.
    #[must_use]
    pub fn looking(mut self, yaw: f32, pitch: f32) -> Self {
        (self.0.yaw, self.0.pitch) = (yaw, pitch);
        self
    }

    /// Pixels across and down, at most 1024 each.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        (self.0.width, self.0.height) = (width, height);
        self
    }

    /// How far the camera sees, in blocks, at most 256.
    #[must_use]
    pub fn distance(mut self, blocks: f32) -> Self {
        self.0.distance = blocks;
        self
    }

    /// Draws no block above height `y`, to show the inside of a building.
    #[must_use]
    pub fn cut_above(mut self, y: i32) -> Self {
        self.0.cut = y;
        self
    }
}

/// The answer of a render of this copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    /// The ticket that [`crate::Ctx::render_image`] returned.
    pub ticket: Ticket,
    /// The PNG file, or why there is none.
    pub result: Result<Vec<u8>, Error>,
}

pub(crate) fn reply(ticket: u64, bytes: &[u8]) -> Rendered {
    let result = match decode_rendered(bytes) {
        Some(answer) => answer.map_err(Error::from),
        None => Err(Error::new("the answer of the renderer is not valid")),
    };
    Rendered {
        ticket: Ticket(ticket),
        result,
    }
}

#[cfg(orewyn_worlds)]
mod calls {
    use super::{Ticket, View};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::WorldHandle;
    use crate::world::host::images::render;

    impl Ctx {
        /// Asks for a picture of a world.
        ///
        /// # Errors
        ///
        /// When the handle is stale, a number of the view is out of range, 2 renders are
        /// open or the permission is missing.
        pub fn render_image(&mut self, world: WorldHandle, view: &View) -> Result<Ticket, Error> {
            Ok(Ticket(render::render(world.to_wit(), &view.0.encode())?))
        }
    }
}
