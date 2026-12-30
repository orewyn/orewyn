//! What the client shows, as far as a move to another instance cares.

use crate::model::WorldInfo;

use crate::edge::context::EdgeContext;

/// Where the client is.
#[derive(Debug, Default)]
pub(crate) struct Place {
    /// The world that the player is in.
    pub(in crate::states) world: String,
    /// The name that the client has for it: a move can change the world and
    /// not the name.
    pub(in crate::states) label: String,
    /// The dimension type of the world that the client loaded.
    pub(in crate::states) kind: String,
    /// Where it last said it was, or was last put.
    pub(in crate::states) at: Option<[f64; 3]>,
    /// Set from the arrival until the next instance has placed the player.
    pub(super) arriving: Option<Box<Arriving>>,
}

impl Place {
    /// The client loads this world.
    pub(in crate::states) fn enter(&mut self, ctx: &EdgeContext, world: &str) {
        world.clone_into(&mut self.world);
        world.clone_into(&mut self.label);
        ctx.dimension_type(world).clone_into(&mut self.kind);
    }
}

#[derive(Debug, Default)]
pub(super) struct Arriving {
    /// The world that the next instance moves the player to, if not its default.
    pub(super) world: Option<WorldInfo>,
    /// Whether it has said the game mode.
    pub(super) mode: bool,
    /// No difference is a reason to load the world.
    pub(super) unchecked: bool,
}
