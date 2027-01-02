//! Players and mobs on claimed blocks: each tick that they are on one (`step-on`), and when
//! they land on one after a fall (`fall-on`).
//!
//! `ponytail:` the block 0.2 below the feet only, so an entity on the edge of a claimed block
//! over another block is not heard of. Upgrade path: the supporting block of the collision.

use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::packed;

use crate::kernel::entities::Entity;
use crate::kernel::entities::wounds::mob_size;
use crate::kernel::events::wire::HitTarget;
use crate::kernel::slot::port::Ask;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::block_of;
use crate::model::GameMode;
use orewyn_contracts::BlockHook;

/// Below the feet, where vanilla looks for the block that is stood on.
const ON: f64 = 0.2;

/// A player or a mob on a block.
#[derive(Debug, Clone, PartialEq)]
pub struct Footstep {
    /// The block, as a packed position.
    pub at: u64,
    /// Who it is.
    pub who: HitTarget,
    /// Whether it is a player who sneaks.
    pub sneaking: bool,
    /// How far it fell to land here, in blocks; 0 for a step.
    pub fallen: f64,
}

/// A footstep that waits for the plugin of the number `owner`.
#[derive(Debug)]
pub(crate) struct Step {
    pub(super) owner: u16,
    pub(super) hook: BlockHook,
    pub(super) footstep: Footstep,
}

/// The block that feet at `[x, y, z]` are on.
fn under([x, y, z]: [f64; 3]) -> Pos {
    block_of([x, y - ON, z])
}

impl State {
    pub(super) fn call_steps(&mut self, world: &str, steps: &[Step]) {
        let Some(&Step { owner, hook, .. }) = steps.first() else {
            return;
        };
        let steps = steps.iter().map(|s| s.footstep.clone()).collect();
        self.lend(world, owner, Ask::Steps { hook, steps });
    }

    /// The plugin that claims `hook` of the block that the feet at `at` are on.
    fn claimant(&self, world: &str, at: [f64; 3], hook: BlockHook) -> Option<(u16, Pos)> {
        let chunks = self.chunks.get(world)?;
        let pos = under(at);
        let state = BlockView::state(chunks, pos)?;
        let owner = chunks.ticks.claimed.owner(state, hook)?;
        Some((owner, pos))
    }

    /// Notes that the player or mob `id`, with its feet at `at`, is on a block, if a plugin
    /// claims `hook` of it.
    pub(crate) fn footstep(&mut self, id: EntityId, at: [f64; 3], hook: BlockHook, fallen: f64) {
        let player = self.members.get(&id);
        let mob = || self.entities.all.get(&id).map(Entity::world);
        let Some(world) = player.or_else(mob).cloned() else {
            return;
        };
        let Some((owner, pos)) = self.claimant(&world, at, hook) else {
            return;
        };
        let (who, sneaking) = if self.members.contains_key(&id) {
            let sneaking = self.body(id).stance.sneaking;
            (HitTarget::Player(self.handles.ensure(id)), sneaking)
        } else if let Some(mob) = self.spawned_target(&world, id) {
            (HitTarget::Entity(mob), false)
        } else {
            return;
        };
        let footstep = Footstep {
            at: packed::block(pos.into()),
            who,
            sneaking,
            fallen,
        };
        if let Some(chunks) = self.chunks.get_mut(&world) {
            let step = Step {
                owner,
                hook,
                footstep,
            };
            chunks.ticks.claimed.steps.push(step);
        }
    }

    /// Notes each player and mob that stands on a block whose steps a plugin claims.
    pub(crate) fn find_steps(&mut self) {
        if self.chunks.iter().all(|(_, c)| !c.ticks.claimed.any()) {
            return;
        }
        let players = self.players.values().copied().filter(|&player| {
            let mode = self.worlds.with_row(player, |c| c.mode);
            mode != Some(GameMode::Spectator)
                && !self.deaths.is_dead(player)
                && self.bodies.get(&player).is_some_and(|b| b.on_ground)
        });
        let players = players.filter_map(|player| {
            let p = self.activity.positions.get(&player)?;
            Some((player, [p.x, p.y, p.z]))
        });
        let mobs = self
            .entities
            .all
            .iter()
            .filter(|(_, e)| e.on_ground && mob_size(e).is_some() && self.simulates(e));
        let standing: Vec<(EntityId, [f64; 3])> = players
            .chain(mobs.map(|(&id, e)| (id, e.position)))
            .collect();
        for (id, at) in standing {
            self.footstep(id, at, BlockHook::StepOn, 0.0);
        }
    }
}
