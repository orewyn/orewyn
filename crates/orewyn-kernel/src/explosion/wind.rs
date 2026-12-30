//! A wind burst: the push of an explosion without its harm.

use orewyn_random::{LegacyRandom, RandomSource as _};
use orewyn_shared::world::behaviour::{BlockView as _, Pos};
use orewyn_shared::world::physics::Aabb;

use super::entities::{PLAYER, impact};
use super::rays::{Met, exploded};
use super::{Blast, ToBlocks};
use crate::kernel::blocks::react::Reactor;
use crate::kernel::blocks::write::Editor;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::combat::Burst;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{CombatCommand, GameMode, PlayerCommand, SoundCategory};

/// What the burst of the wind charge of a breeze is told as. It sounds of the breeze, and
/// a fall after it still counts from where it began.
pub(crate) const BREEZE_CHARGE: &str = "minecraft:breeze_wind_charge";
/// The ticks after a burst in which a landing does not end its hold on the fall.
const GRACE: u64 = 40;
/// The blast resistance of what stops a gust.
const IMMUNE: f32 = 3_600_000.0;

impl State {
    /// A [`Self::gust`] with the sound of a wind charge.
    pub(crate) fn wind_burst(
        &mut self,
        world: &str,
        center: [f64; 3],
        radius: f32,
        multiplier: f64,
        owner: Option<EntityId>,
        cause: &'static str,
    ) {
        self.gust(world, center, radius, multiplier, owner, cause);
        let sound = match cause {
            BREEZE_CHARGE => "entity.breeze.wind_burst",
            _ => "entity.wind_charge.wind_burst",
        };
        self.sound_near(world, center, sound, SoundCategory::Block, (1.0, 1.0));
    }

    /// A wind burst at `center`: it pushes as an explosion of `radius` does, times
    /// `multiplier`, hurts nobody, and sets off the blocks that a gust can: doors, gates,
    /// trapdoors, buttons, levers, bells and candles. Minecarts fly too. `owner` is who caused it
    /// and `cause` the type of the entity that burst.
    pub(crate) fn gust(
        &mut self,
        world: &str,
        center: [f64; 3],
        radius: f32,
        multiplier: f64,
        owner: Option<EntityId>,
        cause: &'static str,
    ) {
        let blast = Blast {
            center,
            radius,
            decay: false,
            owner,
            mob: None,
            entity: None,
            respawn_point: false,
            spares_rails: false,
            to_blocks: ToBlocks::default(),
        };
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let Some(physics) = chunks.providers.physics.as_ref() else {
            return;
        };
        let pushed: Vec<(EntityId, [f64; 3])> = self
            .members
            .iter()
            .filter(|(_, w)| *w == world)
            .filter_map(|(&player, _)| {
                if self.deaths.is_dead(player) || self.flies(player) {
                    return None;
                }
                let feet = self.activity.positions.get(&player)?.block();
                let body = Aabb::of_entity(feet.into(), PLAYER.0, PLAYER.1);
                let hit = impact(blast, chunks, physics.as_ref(), feet, PLAYER.2, body)?;
                let share = multiplier * self.player_push_share(player);
                Some((player, hit.push.map(|v| v * share)))
            })
            .collect();
        for (player, push) in pushed {
            // A fall counts only below the burst that threw the player.
            if let Some(at) = self.activity.positions.get(&player) {
                let (from, until) = (at.block(), self.tick + GRACE);
                let spares_fall = cause != BREEZE_CHARGE;
                let burst = Burst {
                    from,
                    until,
                    cause,
                    spares_fall,
                };
                self.exposure(player).blown_from = Some(burst);
            }
            let push = CombatCommand::Impulse(push);
            self.send_command(player, PlayerCommand::Combat(push));
        }
        self.blow_loose(world, blast, multiplier);
        self.blow_carts(world, blast, multiplier);
        self.blow_blocks(world, blast);
    }

    /// Vanilla does not push a player who flies in creative mode or spectates.
    fn flies(&self, player: EntityId) -> bool {
        let mode = self.worlds.client_of(player).map(|c| c.mode);
        match mode {
            Some(GameMode::Spectator) => true,
            Some(GameMode::Creative) => self.bodies.get(&player).is_some_and(|b| !b.on_ground),
            _ => false,
        }
    }

    /// Sets off the blocks that the gust reaches. Only barriers and bedrock stop it.
    fn blow_blocks(&mut self, world: &str, blast: Blast) {
        let watched = self.watched_changes();
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        for pos in reached(chunks, blast) {
            let Some(chunks) = self.chunks.get_mut(world) else {
                return;
            };
            let Some(state) = chunks.state(pos) else {
                continue;
            };
            let changed = self.blocks.changed.entry(world.to_owned()).or_default();
            let mut editor = Editor::new(chunks, changed);
            editor.live(state, |live, level| live.blown(level, pos));
            let behaviour = editor.chunks.behaviour(state);
            let reaction = behaviour.map(|b| b.blown(&editor, pos, state));
            if let Some(reaction) = reaction {
                Reactor {
                    editor,
                    world,
                    actor: None,
                    watched,
                    deferred: &mut self.blocks.deferred,
                }
                .react(reaction);
            }
        }
    }
}

/// The positions that the rays of the gust reach.
fn reached(chunks: &mut WorldChunks, blast: Blast) -> Vec<Pos> {
    let mut random = std::mem::replace(&mut chunks.blasts, LegacyRandom::new(0));
    let found = exploded(
        blast.center,
        blast.radius,
        || random.next_float(),
        |pos| {
            if !chunks.inside_height(pos[1]) {
                return Met::Outside;
            }
            let name = chunks
                .state(pos)
                .and_then(|s| chunks.registry()?.block_name(s));
            match name {
                Some("minecraft:barrier" | "minecraft:bedrock") => Met::Block(IMMUNE),
                _ => Met::Air,
            }
        },
    );
    chunks.blasts = random;
    found
}
