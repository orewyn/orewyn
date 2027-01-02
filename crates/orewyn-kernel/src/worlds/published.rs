//! What plugins read by point and radius: placed entities, mobs, loose items, minecarts and
//! area effect clouds
//! ([ADR-0518](../../../../docs/adr/ADR-0518-plugins-name-placed-entities-by-uuid.md)). The
//! kernel publishes a kind only once a plugin imports its read.

use std::collections::BTreeMap;

use uuid::Uuid;

use super::mark::Mark;
use super::{Worlds, lock_err};
use crate::model::item::ItemStack;
use orewyn_contracts::contracts::Handle;

mod leashes;
mod wanted;
pub use leashes::{SeenLeash, SeenLeashEnd};
pub use wanted::Wanted;

/// One placed entity, cart or boat as the last tick left it.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    /// The UUID, as a number.
    pub uuid: u128,
    /// Without `minecraft:`.
    pub kind: &'static str,
    /// Where it stands.
    pub position: [f64; 3],
    /// The yaw and the pitch, in degrees.
    pub rotation: [f32; 2],
    /// The rotation step of an item frame or a sign.
    pub turn: u8,
    /// The slot and the network NBT of each stack that it holds or wears.
    pub stacks: Vec<(u8, Vec<u8>)>,
    /// The number of the dye colour of a cushion.
    pub color: Option<u8>,
}

/// One living mob as the last tick left it.
#[derive(Debug, Clone, PartialEq)]
pub struct SeenMob {
    /// The UUID, as a number.
    pub uuid: u128,
    /// Without `minecraft:`.
    pub kind: &'static str,
    /// Its feet.
    pub position: [f64; 3],
    /// What it holds and wears, by the number of the slot.
    pub worn: Vec<(u8, ItemStack)>,
}

/// One loose item as the last tick left it.
#[derive(Debug, Clone, PartialEq)]
pub struct SeenItem {
    /// The UUID, as a number.
    pub uuid: u128,
    /// Where it lies.
    pub position: [f64; 3],
    /// What it holds.
    pub stack: ItemStack,
}

/// One minecart as the last tick left it.
#[derive(Debug, Clone, PartialEq)]
pub struct SeenCart {
    /// The UUID.
    pub uuid: Uuid,
    /// Without `minecraft:`.
    pub kind: &'static str,
    /// Where it is.
    pub position: [f64; 3],
    /// How far it moves in one tick.
    pub velocity: [f64; 3],
}

/// One area effect cloud as the last tick left it.
#[derive(Debug, Clone, PartialEq)]
pub struct SeenCloud {
    /// The UUID.
    pub uuid: Uuid,
    /// Its centre, at the bottom.
    pub position: [f64; 3],
    /// In blocks.
    pub radius: f32,
    /// The ticks until it ends by age; none for one that never does.
    pub ticks_left: Option<u32>,
    /// Whether it is the breath of a dragon.
    pub dragon_breath: bool,
}

/// What plugins read by point and radius, of every kind.
#[derive(Debug, Default)]
pub(super) struct Reads {
    placed: Wanted<Lists<Seen>>,
    mobs: Wanted<Lists<SeenMob>>,
    loose: Wanted<Lists<SeenItem>>,
    carts: Wanted<Lists<SeenCart>>,
    clouds: Wanted<Lists<SeenCloud>>,
    leashes: Wanted<Lists<SeenLeash>>,
}

impl Reads {
    /// A copy for a view.
    pub(super) fn freeze(&self) -> Self {
        Self {
            placed: self.placed.freeze(),
            mobs: self.mobs.freeze(),
            loose: self.loose.freeze(),
            carts: self.carts.freeze(),
            clouds: self.clouds.freeze(),
            leashes: self.leashes.freeze(),
        }
    }

    /// [`Reads::freeze`] for a publication.
    pub(super) fn publish(&self) -> Self {
        Self {
            placed: self.placed.publish(),
            mobs: self.mobs.publish(),
            loose: self.loose.publish(),
            carts: self.carts.publish(),
            clouds: self.clouds.publish(),
            leashes: self.leashes.publish(),
        }
    }

    pub(super) fn changed(&self) -> bool {
        self.placed.changed()
            || self.mobs.changed()
            || self.loose.changed()
            || self.carts.changed()
            || self.clouds.changed()
            || self.leashes.changed()
    }

    pub(super) fn connect(&mut self, mark: &Mark) {
        self.placed.connect(mark);
        self.mobs.connect(mark);
        self.loose.connect(mark);
        self.carts.connect(mark);
        self.clouds.connect(mark);
        self.leashes.connect(mark);
    }
}

/// A thing that stands somewhere and has a UUID.
pub trait Spot: Clone + PartialEq {
    /// Where the views of this kind are kept.
    fn published(worlds: &Worlds) -> &Wanted<Lists<Self>>;
    /// Where it stands.
    fn position(&self) -> [f64; 3];
    /// The UUID, as a number.
    fn uuid(&self) -> u128;
}

macro_rules! spots {
    ($($kind:ident in $field:ident: $uuid:expr;)+) => {$(
        impl Spot for $kind {
            fn published(worlds: &Worlds) -> &Wanted<Lists<Self>> {
                &worlds.reads.$field
            }
            fn position(&self) -> [f64; 3] {
                self.position
            }
            fn uuid(&self) -> u128 {
                let uuid: fn(&Self) -> u128 = $uuid;
                uuid(self)
            }
        }
    )+};
}
spots! {
    Seen in placed: |s| s.uuid;
    SeenMob in mobs: |s| s.uuid;
    SeenItem in loose: |s| s.uuid;
    SeenCart in carts: |s| s.uuid.as_u128();
    SeenCloud in clouds: |s| s.uuid.as_u128();
}

impl Spot for SeenLeash {
    fn published(worlds: &Worlds) -> &Wanted<Lists<Self>> {
        &worlds.reads.leashes
    }
    fn position(&self) -> [f64; 3] {
        self.held.position
    }
    fn uuid(&self) -> u128 {
        self.held.uuid
    }
}

/// The things of one kind of each world.
pub type Lists<T> = BTreeMap<String, Vec<T>>;

impl Worlds {
    /// Says that a plugin imports `read` of `host:entities/read`, so that the kernel publishes
    /// what it answers from now on.
    pub fn want(&self, read: &str) {
        match read {
            "placed" => self.reads.placed.want(),
            "mobs" => self.reads.mobs.want(),
            "items" => self.reads.loose.want(),
            "carts" => self.reads.carts.want(),
            "clouds" => self.reads.clouds.want(),
            "leashes" => self.reads.leashes.want(),
            _ => {}
        }
    }

    pub(crate) fn wants<T: Spot>(&self) -> bool {
        T::published(self).is_wanted()
    }

    /// Replaces what plugins read of one kind in every world.
    pub(crate) fn publish<T: Spot>(&self, all: BTreeMap<String, Vec<T>>) {
        if let Ok(mut held) = T::published(self).of.write()
            && *held != all
        {
            *held = all;
        }
    }

    /// Those within `radius` blocks of `center`, nearest first.
    ///
    /// # Errors
    ///
    /// A handle that is no world.
    pub fn within<T: Spot>(
        &self,
        world: Handle,
        center: [f64; 3],
        radius: f64,
    ) -> Result<Vec<T>, String> {
        let world = self.known(world)?;
        let held = T::published(self).of.read().map_err(|_| lock_err())?;
        let far = |s: &T| {
            let apart = std::iter::zip(s.position(), center).map(|(a, b)| (a - b) * (a - b));
            apart.sum::<f64>()
        };
        let mut near: Vec<(f64, &T)> = held
            .get(&world)
            .into_iter()
            .flatten()
            .map(|s| (far(s), s))
            .filter(|(d, _)| *d <= radius * radius)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.uuid().cmp(&b.1.uuid())));
        Ok(near.into_iter().map(|(_, s)| s.clone()).collect())
    }
}
