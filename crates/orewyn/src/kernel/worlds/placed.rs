//! What `host:entities/read.placed` answers, and the edits that plugins ask of stands and
//! frames ([ADR-0518](../../../../docs/adr/ADR-0518-plugins-name-placed-entities-by-uuid.md)).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

use uuid::Uuid;

use super::table::Table;
use super::{Op, Sender, Worlds, lock_err};
use crate::kernel::entities::{Act, EntityOp};
use crate::kernel::placed::PlacedEdit;
use crate::plugin::contracts::Handle;

/// One placed entity, cart or boat as the last tick left it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Seen {
    pub uuid: u128,
    /// Without `minecraft:`.
    pub kind: &'static str,
    pub position: [f64; 3],
    pub rotation: [f32; 2],
    pub turn: u8,
    /// The slot and the network NBT of each stack that it holds or wears.
    pub stacks: Vec<(u8, Vec<u8>)>,
}

/// The placed entities of each world, published by the kernel while a plugin may ask.
#[derive(Debug, Default)]
pub(super) struct Placements {
    wanted: AtomicBool,
    of: Table<BTreeMap<String, Vec<Seen>>>,
}

impl Placements {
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
    /// Says that a plugin imports `placed`, so the kernel publishes them from now on.
    pub(crate) fn want_placed(&self) {
        self.placed.wanted.store(true, Ordering::Relaxed);
    }

    pub(crate) fn wants_placed(&self) -> bool {
        self.placed.wanted.load(Ordering::Relaxed)
    }

    /// Replaces the placed entities of every world.
    pub(crate) fn publish_placed_views(&self, placed: BTreeMap<String, Vec<Seen>>) {
        if let Ok(mut held) = self.placed.of.write()
            && *held != placed
        {
            *held = placed;
        }
    }

    /// Those within `radius` blocks of `center`, nearest first.
    ///
    /// # Errors
    ///
    /// A handle that is no world.
    pub(crate) fn placed_within(
        &self,
        world: Handle,
        center: [f64; 3],
        radius: f64,
    ) -> Result<Vec<Seen>, String> {
        let world = self.known(world)?;
        let held = self.placed.of.read().map_err(|_| lock_err())?;
        let far = |s: &Seen| {
            let apart = std::iter::zip(s.position, center).map(|(a, b)| (a - b) * (a - b));
            apart.sum::<f64>()
        };
        let mut near: Vec<(f64, Seen)> = held
            .get(&world)
            .into_iter()
            .flatten()
            .filter_map(|s| Some((far(s), s)).filter(|(d, _)| *d <= radius * radius))
            .map(|(d, s)| (d, s.clone()))
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.uuid.cmp(&b.1.uuid)));
        Ok(near.into_iter().map(|(_, s)| s).collect())
    }

    /// Asks to change the stand or frame `uuid` of a world at the end of the tick.
    ///
    /// # Errors
    ///
    /// A handle that is no world.
    pub(crate) fn edit_placed(
        &self,
        by: &Sender<'_>,
        world: Handle,
        uuid: Uuid,
        change: PlacedEdit,
    ) -> Result<(), String> {
        let world = self.known(world)?;
        let op = EntityOp::Placed {
            world,
            uuid,
            change,
        };
        self.push(by, Op::Entity(op))
    }

    /// Asks to act on the player or entity with `uuid` at the end of the tick. A `Place`
    /// goes to the world of `to`, if given.
    ///
    /// # Errors
    ///
    /// A handle that is no world.
    pub(crate) fn act_on(
        &self,
        by: &Sender<'_>,
        uuid: Uuid,
        to: Option<Handle>,
        mut act: Act,
    ) -> Result<(), String> {
        if let (Some(to), Act::Place { world, .. }) = (to, &mut act) {
            *world = Some(self.known(to)?);
        }
        let act = Box::new(act);
        self.push(by, Op::Entity(EntityOp::Act { uuid, act }))
    }
}
