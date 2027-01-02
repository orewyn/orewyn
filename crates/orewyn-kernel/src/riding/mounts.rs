//! The mobs of the provider that players ride
//! ([ADR-0736](../../../../docs/adr/ADR-0736-the-provider-of-mobs-says-how-they-are-ridden.md)).
//! The client of the rider who steers moves a mount; the kernel checks each move.

use orewyn_shared::world::mobs::{FASTEST, Mount, NativeMobs};
use orewyn_shared::world::physics::{Aabb, Physics};

use super::reins::Reins;
use crate::kernel::boat::drive::{TOO_FAST, WRONG, squared};
use crate::kernel::boat::float::Sea;
use crate::kernel::entities::camel;
use crate::kernel::entities::{Entity, worn_slot};
use crate::kernel::flight::{NORMAL_GRAVITY, Steered};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{AttributeState, DismountReason, PlayerCommand, Steering};

/// How far below its feet a mount finds its floor.
const FLOOR: f64 = 0.1;

/// How players ride `e` once it is grown, as the provider `mobs` of its world says.
pub(crate) fn grown_mount(e: &Entity, mobs: Option<&dyn NativeMobs>) -> Option<Mount> {
    if e.owner.is_some() || e.steered {
        return None;
    }
    let mut mount = mobs?.mount(e.kind.info()?.name)?;
    if let Some(own) = e.attributes {
        (mount.speed, mount.jump) = (own.speed, own.jump);
    }
    Some(mount)
}

impl State {
    /// How players ride `mob`: nothing for one that no provider makes a mount, or a baby.
    pub(crate) fn mount_of(&self, mob: EntityId) -> Option<Mount> {
        let baby = self.entities.all.get(&mob)?.life.is_baby();
        let mount = self.mount_of_grown(mob).filter(|_| !baby)?;
        Some(self.heeded(mob, mount))
    }

    /// `mount` at the speed and jump that plugins changed, as fast as any mob at most.
    fn heeded(&self, mob: EntityId, mut mount: Mount) -> Mount {
        if let Some(e) = self.entities.all.get(&mob) {
            mount.speed = e.changed("movement_speed", mount.speed).min(FASTEST);
            mount.jump = e.changed("jump_strength", mount.jump).min(FASTEST);
        }
        mount
    }

    /// How players ride `mob` once it is grown, at its own speed and jump.
    pub(crate) fn mount_of_grown(&self, mob: EntityId) -> Option<Mount> {
        let e = self.entities.all.get(&mob)?;
        let providers = &self.chunks.get(e.world())?.providers;
        grown_mount(e, providers.mobs.as_deref())
    }

    /// What the client of a rider must know to move the mount `mob`.
    pub(crate) fn mount_states(&self, mob: EntityId) -> Vec<AttributeState> {
        // A baby is told too: it grows up while its viewers watch.
        let Some(mount) = self.mount_of_grown(mob) else {
            return Vec::new();
        };
        let mount = self.heeded(mob, mount);
        let flight = mount.flight.map(|f| ("flying_speed", f));
        let health = self.entities.all.get(&mob).and_then(|e| {
            let own = f64::from(e.own_max_health()?);
            Some(("max_health", e.changed("max_health", own)))
        });
        [
            ("movement_speed", mount.speed),
            ("jump_strength", mount.jump),
        ]
        .into_iter()
        .chain(flight)
        .chain(health)
        .map(|(attribute, base)| AttributeState {
            attribute: attribute.to_owned(),
            base,
            modifiers: Vec::new(),
        })
        .collect()
    }

    /// Whether `rider` holds what the mount `vehicle` is steered with, if it needs anything.
    pub(super) fn has_steering_item(&self, rider: EntityId, vehicle: EntityId) -> bool {
        let Some(item) = self.mount_of(vehicle).and_then(|m| m.steer) else {
            return true;
        };
        let Some(inventory) = self.inventories.players.get(&rider) else {
            return false;
        };
        [36 + usize::from(inventory.selected), 45]
            .iter()
            .filter_map(|&slot| inventory.own.get(slot)?.as_ref())
            .any(|held| held.kind.name == item)
    }

    /// Whether `mob` is tamed by riding and not yet, so that it takes no saddle.
    pub(crate) fn breaks_in_wild(&self, mob: EntityId) -> bool {
        let wild = |e: &Entity| e.tame.is_none();
        self.entities.all.get(&mob).is_some_and(wild)
            && self.mount_of_grown(mob).is_some_and(|m| m.breaks_in)
    }

    /// Whether `mob` wears what saddles it, if it needs anything.
    pub(crate) fn is_saddled(&self, mob: EntityId, mount: &Mount) -> bool {
        let Some(saddle) = mount.saddle.as_deref() else {
            return true;
        };
        let worn = self
            .entities
            .all
            .get(&mob)
            .and_then(|e| e.gear.as_deref()?.get(worn_slot(saddle)));
        worn.is_some_and(|s| s.kind.name == saddle)
    }

    /// The mount that `player` steers, and what it is.
    pub(super) fn reins_of(&self, player: EntityId) -> Option<(EntityId, Mount)> {
        let vehicle = self.entities.riding.vehicle_of(player)?;
        let first = self.entities.riding.riders(vehicle).first() == Some(&player);
        let mount = self.mount_of(vehicle)?;
        let may = first && self.is_saddled(vehicle, &mount);
        (may && self.has_steering_item(player, vehicle)).then_some((vehicle, mount))
    }

    /// Whether the client of a rider moves `mob`, so that the kernel does not.
    pub(crate) fn is_reined(&self, mob: EntityId) -> bool {
        let driver = self.entities.riding.riders(mob).first();
        driver.is_some_and(|&d| self.reins_of(d).is_some_and(|(v, _)| v == mob))
    }

    /// Moves the mount that `player` steers, or puts the client's back. Returns whether it
    /// steers one.
    pub(crate) fn steer_mount(&mut self, player: EntityId, to: Steering) -> bool {
        let Some((mob, mount)) = self.reins_of(player) else {
            return false;
        };
        let (Some(e), Some(hull)) = (self.entities.all.get(&mob), self.hull_of(mob)) else {
            return true;
        };
        let (from, ground) = (e.position, e.on_ground);
        let Some(chunks) = self.chunks.get(e.world()) else {
            return true;
        };
        let finite =
            to.position.iter().all(|v| v.is_finite()) && to.yaw.is_finite() && to.pitch.is_finite();
        let mut supported = to.on_ground;
        let mut blocked =
            !finite || squared(to.position, from) > TOO_FAST || camel::gets_nowhere(e, to.position);
        if let Some(physics) = chunks.providers.physics.as_deref().filter(|_| !blocked) {
            let sea = Sea { chunks, physics };
            let size = [hull.width, hull.height];
            blocked = stopped(&sea, physics, size, [from, to.position], ground);
            supported = holds_up(&sea, physics, size, to.position);
        }
        let tick = self.tick;
        let reins = (self.entities.riding.reins.entry(mob))
            .or_insert_with(|| Reins::new(&mount, tick.saturating_sub(1), from[1]));
        // The kernel moves a mount that nobody steers, also up a hill.
        if ground {
            reins.stands_at(from[1]);
        }
        if blocked
            || reins
                .take(&mount, tick, [from, to.position], supported)
                .is_err()
        {
            self.put_mount_back(player);
            return true;
        }
        // One that flies stays up by itself.
        let pull = (mount.flight.is_none() && !e.no_gravity())
            .then(|| e.heeded_gravity().unwrap_or(NORMAL_GRAVITY));
        let moved = Steered {
            from,
            to: to.position,
            width: hull.width,
            height: hull.height,
            gravity: pull.unwrap_or(0.0),
        };
        if let Some(e) = self.entities.all.get_mut(&mob) {
            e.position = to.position;
            e.velocity = [0.0; 3];
            e.on_ground = supported;
            e.rotation = [to.yaw % 360.0, to.pitch.clamp(-90.0, 90.0)];
            e.head = Some(e.rotation[0]);
        }
        // Only a move that counts is a speed, which a spear reads.
        self.note_motion(player, from, to.position);
        // The kernel does not move it, so its falls are followed here.
        if mount.flight.is_none() {
            self.mob_fell(mob, from[1] - to.position[1]);
        }
        self.note_vehicle_floating(player, &moved);
        self.mob_scratched(mob, from);
        true
    }

    /// Puts the client of a driver back where the instance has its mount. Returns whether it
    /// steers one.
    pub(crate) fn put_mount_back(&mut self, player: EntityId) -> bool {
        let Some((mob, _)) = self.reins_of(player) else {
            return false;
        };
        let Some(e) = self.entities.all.get(&mob) else {
            return true;
        };
        let back = Steering {
            position: e.position,
            yaw: e.rotation[0],
            pitch: e.rotation[1],
            on_ground: e.on_ground,
        };
        self.actions.ride_held.insert(player, back.position);
        self.send_command(player, PlayerCommand::MoveVehicle(back));
        true
    }

    /// Every player gets off `mob`, as its mind says.
    pub(crate) fn throw_off(&mut self, mob: EntityId) {
        for rider in self.entities.riding.riders(mob).to_vec() {
            self.get_off(rider, DismountReason::Thrown);
        }
    }
}

/// Whether the blocks do not let a mount of `size` go between the two places.
fn stopped(
    sea: &Sea<'_>,
    physics: &dyn Physics,
    [width, height]: [f64; 2],
    [from, to]: [[f64; 3]; 2],
    ground: bool,
) -> bool {
    let old = Aabb::of_entity(from.into(), width, height);
    let new = Aabb::of_entity(to.into(), width, height);
    let motion = std::array::from_fn(|a| to[a] - from[a]);
    let [x, _, z] = <[f64; 3]>::from(physics.collide(sea, old, motion.into(), 0.0, ground));
    let (dx, dz) = (motion[0] - x, motion[2] - z);
    (dx.mul_add(dx, dz * dz) > WRONG && physics.is_free(sea, old)) || physics.enters(sea, old, new)
}

/// Whether a floor or a liquid holds a mount at `at`.
fn holds_up(sea: &Sea<'_>, physics: &dyn Physics, [width, _]: [f64; 2], at: [f64; 3]) -> bool {
    let under = Aabb::of_entity([at[0], at[1] - FLOOR, at[2]].into(), width, FLOOR);
    let [x, y, z] = crate::kernel::vehicle::block_of(at);
    !physics.is_free(sea, under)
        || [y, y - 1].into_iter().any(|y| {
            let state = orewyn_shared::world::physics::BlockReader::block(sea, x, y, z);
            state.is_some_and(|s| physics.is_water(s) || physics.is_lava(s))
        })
}
