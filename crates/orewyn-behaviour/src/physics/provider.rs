//! `vanilla:physics` as the kernel and the plugins ask it.

use orewyn_shared::world::physics::{Aabb, BlockReader, Drive, Keys, Mover, Physics};
use orewyn_shared::world::{BlockPos, Vec3};

use super::VanillaPhysics;
use super::collide::{self, Who};

/// A box of which only its place is known: it stands on the scaffolding
/// below its feet.
fn standing(body: Aabb) -> Who {
    Who {
        bottom: body.min.y,
        descending: false,
        fall: 0.0,
        strides: false,
    }
}

/// Whether a box may be where it is: nobody knows here that it sneaks its way
/// down through scaffolding, so it may.
fn sinking(body: Aabb) -> Who {
    Who {
        descending: true,
        ..standing(body)
    }
}

impl Physics for VanillaPhysics {
    fn boxes(&self, state: u32) -> &[Aabb] {
        self.shapes.of(state)
    }

    fn collide(
        &self,
        blocks: &dyn BlockReader,
        body: Aabb,
        motion: Vec3,
        step: f64,
        on_ground: bool,
    ) -> Vec3 {
        #[expect(clippy::cast_possible_truncation, reason = "a step height")]
        let step = step as f32;
        let who = Some(standing(body));
        self.walk(blocks, body, motion.into(), step, (on_ground, who))
            .into()
    }

    fn is_free(&self, blocks: &dyn BlockReader, body: Aabb) -> bool {
        let body = body.shrunk(collide::EPSILON);
        self.no_collision(blocks, body, Some(sinking(body)))
    }

    fn enters(&self, blocks: &dyn BlockReader, from: Aabb, to: Aabb) -> bool {
        // As vanilla: per block, with both boxes shrunk by 1e-5, and the shapes
        // as the feet find them before the move.
        let who = Some(sinking(from));
        let (from, to) = (from.shrunk(1.0e-5), to.shrunk(1.0e-5));
        let mut entered = false;
        self.around(blocks, to, who, |_, shape, origin| {
            let meets = |area| {
                shape
                    .iter()
                    .any(|b| b.moved(origin.into()).intersects(area))
            };
            entered = entered || (meets(&to) && !meets(&from));
        });
        entered
    }

    fn tick(&self, blocks: &dyn BlockReader, body: &mut Mover, keys: Keys) {
        self.player_tick(blocks, body, keys);
    }

    fn live(&self, blocks: &dyn BlockReader, body: &mut Mover, drive: Drive) {
        self.living_tick(blocks, body, drive);
    }

    fn water_height(&self, blocks: &dyn BlockReader, pos: BlockPos) -> Option<(f64, bool)> {
        self.water_at(blocks, pos.into())
    }

    fn is_water(&self, state: u32) -> bool {
        self.traits_of(Some(state)).fluid.is_some_and(|f| !f.lava)
    }

    fn is_lava(&self, state: u32) -> bool {
        self.traits_of(Some(state)).fluid.is_some_and(|f| f.lava)
    }

    fn climbable(&self, state: u32) -> bool {
        self.traits_of(Some(state)).climbable
    }

    fn clip(&self, blocks: &dyn BlockReader, from: Vec3, to: Vec3) -> Option<Vec3> {
        self.first_hit(blocks, from.into(), to.into())
            .map(Into::into)
    }

    fn trace(
        &self,
        blocks: &dyn BlockReader,
        from: Vec3,
        to: Vec3,
        what: &orewyn_shared::world::rays::Blocks,
    ) -> Option<orewyn_shared::world::rays::BlockHit> {
        self.traced(blocks, from.into(), to.into(), what)
    }

    fn current(&self, blocks: &dyn BlockReader, body: Aabb, velocity: Vec3) -> Vec3 {
        self.current_on(blocks, body, velocity.into()).into()
    }

    fn wet(&self, blocks: &dyn BlockReader, body: Aabb) -> bool {
        self.water_reaches(blocks, body)
    }
}
