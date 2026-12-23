//! What the prediction asks about the world around a player, answered by the
//! host.

use alloc::collections::BTreeMap;

use orewyn::prelude::*;

use crate::movement::predict::material::Material;
use crate::movement::predict::{Push, Space};

/// The world around one player, as the host tells it.
pub(crate) struct Host<'a> {
    pub ctx: &'a mut Ctx,
    pub world: WorldHandle,
    pub player: PlayerHandle,
    /// Counts the players who are close enough to push this one.
    pub crowd: &'a dyn Fn() -> u8,
    pub materials: &'a mut BTreeMap<BlockState, Material>,
    /// The world has physics, as far as anybody asked.
    pub physics: bool,
}

impl Space for Host<'_> {
    fn collide(&mut self, pushes: &[Push]) -> Option<Vec<[f64; 3]>> {
        let boxes: Vec<BoxMove> = pushes
            .iter()
            .map(|p| BoxMove {
                height: p.height,
                ..BoxMove::player(p.feet, p.motion, p.on_ground)
            })
            .collect();
        let got = self.ctx.collide(self.world, &boxes);
        self.physics = got.is_ok();
        got.ok()
    }

    fn materials(&mut self, at: &[[i32; 3]]) -> Option<Vec<Material>> {
        let blocks = self.ctx.blocks(self.world, at).ok()?;
        blocks
            .into_iter()
            .map(|state| {
                let state = state?;
                if let Some(m) = self.materials.get(&state) {
                    return Some(*m);
                }
                let m = Material::of(&self.ctx.block_state_name(state).ok()?);
                self.materials.insert(state, m);
                Some(m)
            })
            .collect()
    }

    fn gliding(&mut self) -> bool {
        self.ctx.stance(self.player).is_ok_and(|s| s.gliding)
    }

    fn crowd(&mut self) -> u8 {
        (self.crowd)()
    }
}
