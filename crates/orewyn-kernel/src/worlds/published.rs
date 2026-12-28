//! What plugins read by point and radius: placed entities, loose items and minecarts
//! ([ADR-0518](../../../../docs/adr/ADR-0518-plugins-name-placed-entities-by-uuid.md)). The
//! kernel publishes a kind only once a plugin imports its read.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

use uuid::Uuid;

use super::table::Table;
use super::{Worlds, lock_err};
use crate::model::item::ItemStack;
use orewyn_contracts::contracts::Handle;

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

/// A thing that stands somewhere and has a UUID.
pub trait Spot: Clone + PartialEq {
    /// Where the views of this kind are kept.
    fn published(worlds: &Worlds) -> &Published<Self>;
    /// Where it stands.
    fn position(&self) -> [f64; 3];
    /// The UUID, as a number.
    fn uuid(&self) -> u128;
}

macro_rules! spots {
    ($($kind:ident in $field:ident: $uuid:expr;)+) => {$(
        impl Spot for $kind {
            fn published(worlds: &Worlds) -> &Published<Self> {
                &worlds.$field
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
    SeenItem in loose: |s| s.uuid;
    SeenCart in carts: |s| s.uuid.as_u128();
}

/// One kind of thing of each world.
#[derive(Debug)]
pub struct Published<T> {
    wanted: AtomicBool,
    of: Table<BTreeMap<String, Vec<T>>>,
}

impl<T> Default for Published<T> {
    fn default() -> Self {
        Self {
            wanted: AtomicBool::new(false),
            of: Table::default(),
        }
    }
}

impl<T: PartialEq> Published<T> {
    /// A copy for a view.
    pub(super) fn freeze(&self) -> Self {
        Self {
            wanted: AtomicBool::new(self.wanted.load(Ordering::Relaxed)),
            of: self.of.freeze(),
        }
    }

    pub(super) fn same(&self, frozen: &Self) -> bool {
        self.of.same(&frozen.of)
    }
}

impl Worlds {
    /// Says that a plugin imports `read` of `host:entities/read`, so that the kernel publishes
    /// what it answers from now on.
    pub fn want(&self, read: &str) {
        let wanted = match read {
            "placed" => &self.placed.wanted,
            "items" => &self.loose.wanted,
            "carts" => &self.carts.wanted,
            _ => return,
        };
        wanted.store(true, Ordering::Relaxed);
    }

    pub(crate) fn wants<T: Spot>(&self) -> bool {
        T::published(self).wanted.load(Ordering::Relaxed)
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
