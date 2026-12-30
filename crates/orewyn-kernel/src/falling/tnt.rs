//! Primed TNT: how it starts, flies and ends, as vanilla's `PrimedTnt`.

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::{BlockView as _, Effect, Pos};
use orewyn_shared::world::game_rules::{TNT_EXPLODES, TNT_EXPLOSION_DROP_DECAY};
use orewyn_shared::world::physics::{Aabb, Physics};
use orewyn_shared::world::ticks::TickRandom;

use super::step::{BLOCKED, Blocks, DRAG, GRAVITY, SIZE};
use super::{Faller, chunk_at};
use crate::kernel::blocks::effects::Cue;
use crate::kernel::blocks::write::Editor;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::entities::Gravity;
use crate::kernel::explosion::{Blast, TNT_RADIUS, ToBlocks};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The fuse of TNT that something lit; an explosion gives a shorter, random one.
pub(crate) const FUSE: u16 = 80;
/// Where in its height TNT explodes.
const MIDDLE: f64 = SIZE * 0.0625;
/// What TNT that lies on the ground keeps of its speed, and how it bounces.
const SLIDE: [f64; 3] = [0.7, -0.5, 0.7];
/// Keeps the random source of a priming apart from the others.
const SALT: u64 = 0x7E7;

impl Editor<'_> {
    /// A primed TNT in the block at `pos`, which the caller removes. False where the world
    /// lets none explode or has no physics.
    pub(crate) fn spawn_tnt(&mut self, pos: Pos, fuse: u16, owner: Option<EntityId>) -> bool {
        let state = self.chunks.state(pos);
        state.is_some_and(|state| self.spawn_tnt_of(state, pos, fuse, owner))
    }

    /// As [`Self::spawn_tnt`], for TNT that looks as `state` where no such block is.
    pub(crate) fn spawn_tnt_of(
        &mut self,
        state: u32,
        pos: Pos,
        fuse: u16,
        owner: Option<EntityId>,
    ) -> bool {
        let [x, y, z] = pos;
        let loaded = self.chunks.state(pos).is_some();
        if !loaded || !self.tnt_explodes() || self.chunks.providers.physics.is_none() {
            return false;
        }
        let cell = pos.map(|v| i64::from(v).cast_unsigned());
        let now = self.chunks.now().cast_unsigned();
        let mut random = TickRandom::new(&[
            self.chunks.seed().cast_unsigned(),
            SALT,
            cell[0],
            cell[1],
            cell[2],
            now,
        ]);
        let turn = f64::from(random.next_below(1 << 20)) / f64::from(1 << 20);
        let angle = turn * std::f64::consts::TAU;
        let position = [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5];
        self.chunks.falls.add(Faller {
            state,
            position,
            velocity: [-libm::sin(angle) * 0.02, 0.2, -libm::cos(angle) * 0.02],
            fuse: Some(fuse),
            owner,
            gravity: Gravity::Pulls,
            time: 0,
            column: 0,
            distance: 0.0,
            slowed: None,
            nbt: Vec::new(),
        });
        self.chunks.touch(ChunkPos::of_block(x, z));
        true
    }

    /// Primed TNT in place of the TNT block at `pos`, and its sound.
    pub(crate) fn light_tnt(&mut self, pos: Pos, owner: Option<EntityId>) {
        let explosive = self.chunks.state(pos).is_some_and(|s| {
            let provider = self.chunks.behaviour(s);
            provider.is_some_and(|b| b.is_explosive(s))
        });
        if explosive && self.spawn_tnt(pos, FUSE, owner) {
            self.hiss(pos);
            let air = self.chunks.air();
            self.set(pos, air, true);
        }
    }

    /// Primed TNT with the full fuse and its sound, for a caller that removes the block.
    pub(crate) fn prime(&mut self, pos: Pos) -> bool {
        let lit = self.spawn_tnt(pos, FUSE, None);
        if lit {
            self.hiss(pos);
        }
        lit
    }

    /// The sound of TNT that was just primed.
    pub(crate) fn hiss(&mut self, pos: Pos) {
        let sounds = self
            .chunks
            .state(pos)
            .and_then(|s| self.chunks.behaviour(s)?.explosion_sounds());
        if let Some([primed, _]) = sounds {
            self.changed.cues.push(Cue::new(pos, Effect::Sound(primed)));
        }
    }

    fn tnt_explodes(&self) -> bool {
        self.chunks.game_rules().bool(TNT_EXPLODES)
    }

    /// One tick of primed TNT, which is out of the list while it moves.
    pub(super) fn step_tnt(&mut self, id: u64, mut tnt: Faller, physics: &dyn Physics) {
        let from = chunk_at(tnt.position);
        tnt.time = tnt.time.saturating_add(1);
        tnt.velocity[1] -= tnt.gravity.of(GRAVITY);
        let way = tnt.velocity;
        let body = Aabb::of_entity(tnt.position.into(), SIZE, SIZE);
        let done =
            <[f64; 3]>::from(physics.collide(&Blocks(self.chunks), body, way.into(), 0.0, false));
        tnt.position = std::array::from_fn(|a| tnt.position[a] + done[a]);
        let stopped: [bool; 3] = std::array::from_fn(|a| (done[a] - way[a]).abs() > BLOCKED);
        for (v, stopped) in tnt.velocity.iter_mut().zip(stopped) {
            *v = if stopped { 0.0 } else { *v * DRAG };
        }
        if stopped[1] && way[1] < 0.0 {
            tnt.velocity = std::array::from_fn(|a| tnt.velocity[a] * SLIDE[a]);
        }
        self.chunks.touch(from);
        let fuse = tnt.fuse.unwrap_or_default().saturating_sub(1);
        tnt.fuse = Some(fuse);
        // As vanilla: a current takes TNT that goes on, for its next move. Falling blocks
        // look for none.
        if fuse > 0 {
            let body = Aabb::of_entity(tnt.position.into(), SIZE, SIZE);
            let by =
                <[f64; 3]>::from(physics.current(&Blocks(self.chunks), body, tnt.velocity.into()));
            tnt.velocity = std::array::from_fn(|a| tnt.velocity[a] + by[a]);
        }
        let (position, owner) = (tnt.position, tnt.owner);
        self.chunks.falls.all.insert(id, tnt);
        if let Some(to) = self.chunks.falls.moved(id, from) {
            self.chunks.touch(to);
        }
        if fuse > 0 {
            return;
        }
        self.chunks.falls.remove(id);
        if self.tnt_explodes() {
            let decay = self.chunks.game_rules().bool(TNT_EXPLOSION_DROP_DECAY);
            self.changed.blasts.push(Blast {
                center: [position[0], position[1] + MIDDLE, position[2]],
                radius: TNT_RADIUS,
                decay,
                owner,
                mob: None,
                entity: Some("tnt"),
                respawn_point: false,
                spares_rails: false,
                to_blocks: ToBlocks::default(),
            });
        }
    }
}

/// The TNT block as it looks when it is not yet lit.
fn tnt_state(chunks: &WorldChunks) -> Option<u32> {
    let registry = chunks.registry()?;
    registry.state_id("minecraft:tnt", &[("unstable", "false")])
}

impl Editor<'_> {
    /// Primed TNT in the block at `pos`, where no TNT block need be.
    pub(crate) fn spawn_loose_tnt(&mut self, pos: Pos, fuse: u16, owner: Option<EntityId>) -> bool {
        let state = tnt_state(self.chunks);
        state.is_some_and(|state| self.spawn_tnt_of(state, pos, fuse, owner))
    }
}

impl State {
    /// A dispenser's TNT: primed in the block at `pos`, with its sound.
    pub(crate) fn dispense_tnt(&mut self, world: &str, pos: Pos) -> bool {
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        let Some(chunks) = self.chunks.get_mut(world) else {
            return false;
        };
        let Some(tnt) = tnt_state(chunks) else {
            return false;
        };
        let mut editor = Editor::new(chunks, changed);
        let lit = editor.spawn_tnt_of(tnt, pos, FUSE, None);
        if lit {
            let sounds = editor
                .chunks
                .behaviour(tnt)
                .and_then(|b| b.explosion_sounds());
            if let Some([primed, _]) = sounds {
                editor
                    .changed
                    .cues
                    .push(Cue::new(pos, Effect::Sound(primed)));
            }
        }
        lit
    }
}
