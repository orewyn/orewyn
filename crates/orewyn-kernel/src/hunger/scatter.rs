//! The random teleport of an eaten chorus fruit, as vanilla's `teleport_randomly`
//! ([ADR-3142](../../../../docs/adr/ADR-3142-chorus-fruit-teleports-in-the-kernel.md)).

use orewyn_shared::world::behaviour::{BlockView as _, Pos, Traits};
use orewyn_shared::world::border::Bounds;
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::ticks::TickRandom;

use crate::kernel::region::Position;

use crate::kernel::chunks::WorldChunks;
use crate::kernel::events::wire::{Teleport, TeleportCause};
use crate::kernel::movement::{Loaded, WIDTH};
use crate::kernel::portals::highest;
use crate::kernel::projectiles::unit;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::ClientOp;
use crate::model::{CombatCommand, DismountReason, PlayerCommand, SoundCategory};

/// The places that one fruit tries.
const ATTEMPTS: u32 = 16;
const SALT: u64 = 0x43_48_4F_52_55_53;
const SOUND: &str = "item.chorus_fruit.teleport";
/// The level event of the particles that lead from the old place to the new one.
const TRAIL: i32 = 2017;
/// The entity event of the portal particles around whoever teleported.
const PARTICLES: i8 = 46;
const GROUND: &str = "minecraft:entities_can_teleport_to";
const FORBIDDEN: &str = "minecraft:consumable_does_not_teleport_to";

/// What a search for a landing place reads.
struct Search<'a> {
    state: &'a State,
    chunks: &'a WorldChunks,
    bounds: Bounds,
    height: f64,
}

impl Search<'_> {
    fn traits(&self, pos: Pos) -> Option<Traits> {
        self.chunks.traits(self.chunks.state(pos)?)
    }

    fn tagged(&self, pos: Pos, tag: &str) -> Option<bool> {
        let blocks = self.state.commands.block_tags.get(tag)?;
        let name = self.chunks.block_name_at(pos);
        Some(name.is_some_and(|name| blocks.contains(name)))
    }

    /// Where the player lands for a random point: down from it, block by block, onto the
    /// first ground, if there is room for it there.
    fn landing(&self, [x, mut y, z]: [f64; 3]) -> Option<[f64; 3]> {
        let edge = self.bounds.clamp(x, z);
        let (x, z) = (edge.x, edge.z);
        self.chunks.state(block([x, y, z]))?;
        let bottom = f64::from(self.chunks.dimension().min_y + 1);
        while y >= bottom {
            let below = block([x, y - 1.0, z]);
            let ground = self
                .tagged(below, GROUND)
                .unwrap_or_else(|| self.traits(below).is_some_and(|t| t.blocks_motion));
            if ground {
                let fits = self.tagged(below, FORBIDDEN) != Some(true) && self.fits([x, y, z]);
                return fits.then_some([x, y, z]);
            }
            y -= 1.0;
        }
        None
    }

    /// Whether a player at `feet` touches no block, no fluid and nothing forbidden.
    fn fits(&self, feet: [f64; 3]) -> bool {
        let body = Aabb::of_entity(feet.into(), WIDTH, self.height);
        let physics = self.chunks.providers.physics.as_deref();
        let clear = physics.is_none_or(|p| p.is_free(&Loaded(Some(self.chunks)), body));
        let low = block(body.min.into());
        let high = block(<[f64; 3]>::from(body.max).map(|v| v - 1.0e-7));
        clear
            && (low[0]..=high[0]).all(|x| {
                (low[1]..=high[1]).all(|y| {
                    (low[2]..=high[2]).all(|z| {
                        let traits = self.traits([x, y, z]);
                        let solid = physics.is_none() && traits.is_some_and(|t| t.blocks_motion);
                        !solid
                            && !traits.is_some_and(|t| t.fluid)
                            && self.tagged([x, y, z], FORBIDDEN) != Some(true)
                    })
                })
            })
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a block coordinate; saturates"
)]
fn block(at: [f64; 3]) -> Pos {
    at.map(|v| v.floor() as i32)
}

/// The data of the trail: how far it leads on each axis, a byte each.
fn trail(from: Pos, to: Pos) -> i32 {
    let byte = |axis: usize| {
        let step =
            to.get(axis).copied().unwrap_or_default() - from.get(axis).copied().unwrap_or_default();
        step.clamp(-127, 127) + 127
    };
    byte(0) << 16 | byte(1) << 8 | byte(2)
}

impl State {
    /// Moves the player to a random place in a cube `diameter` wide around it, if one of
    /// the tries finds room.
    pub(super) fn scatter(&mut self, player: EntityId, diameter: f32) {
        // As vanilla, it gets off what it rides even if it finds no place.
        if self.entities.riding.vehicle_of(player).is_some() {
            self.unseat_player(player, DismountReason::Teleport);
        }
        let (Some(world), Some(at)) = (
            self.members.get(&player).cloned(),
            self.activity.positions.get(&player).copied(),
        ) else {
            return;
        };
        let bounds = self.border_of(&world).bounds();
        let height = self.player_height(player);
        let Some(chunks) = self.chunks.get(&world) else {
            return;
        };
        let search = Search {
            state: self,
            chunks,
            bounds,
            height,
        };
        let mut random = TickRandom::new(&[SALT, self.tick, player.0]);
        let mut offset = || (unit(&mut random) - 0.5) * f64::from(diameter);
        let lowest = f64::from(chunks.dimension().min_y);
        let top = f64::from(highest(chunks.dimension()));
        let found = (0..ATTEMPTS).find_map(|_| {
            let x = at.x + offset();
            let y = (at.y + offset()).clamp(lowest, top);
            search.landing([x, y, at.z + offset()])
        });
        if let Some(position) = found {
            let to = Teleport {
                world,
                position,
                rotation: [at.yaw, at.pitch],
                cause: TeleportCause::ChorusFruit,
                moves: false,
            };
            self.ask_teleport(player, to);
        }
    }

    /// Takes the player there, with the sound and the particles.
    pub(crate) fn scattered(&mut self, player: EntityId, to: &Teleport) {
        let from = self.activity.positions.get(&player).map(Position::block);
        let op = ClientOp::Teleport {
            position: to.position,
            rotation: to.rotation,
        };
        self.apply_client(player, op);
        let loudness = (1.0, 1.0);
        let category = SoundCategory::Player;
        self.sound_near(&to.world, to.position, SOUND, category, loudness);
        if let Some(from) = from.map(block) {
            self.level_event(&to.world, from, TRAIL, trail(from, block(to.position)));
        }
        self.tracking.status(to.world.clone(), player, PARTICLES);
        let own = CombatCommand::Status(PARTICLES);
        self.send_command(player, PlayerCommand::Combat(own));
    }
}
