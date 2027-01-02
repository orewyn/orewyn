//! How the listeners and what travels to them split by world.

use super::Vibrations;
use super::ears::Ears;
use crate::kernel::split::{Part, Split};
#[cfg(test)]
use {
    super::Flight,
    crate::kernel::store::EntityId,
    crate::model::particles::VibrationTarget,
    orewyn_shared::world::BlockPos,
    orewyn_shared::world::vibrations::{Heard, Listener, Vibration},
};

impl Split for Vibrations {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            ears,
            flights,
            strides,
        } = self;
        // A flight goes with its listener, which hears no other while it travels, also when
        // the listener has moved to another world. So this asks the ears before they split.
        let flights = flights
            .extract_if(.., |key, flight| {
                let world = ears.all.get(key).map_or(&flight.world, |(world, _)| world);
                part.has_world(world)
            })
            .collect();
        Self {
            ears: ears.split(part),
            flights,
            strides: strides.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            ears,
            mut flights,
            strides,
        } = other;
        self.ears.join(ears);
        self.flights.append(&mut flights);
        self.strides.join(strides);
    }
}

#[cfg(test)]
impl Vibrations {
    /// Listeners in blocks, each with the world where it is and the world where its flight
    /// set out, and walkers part of the way to their next step.
    pub(crate) fn sample(listeners: &[(u32, &str, &str)], walkers: &[EntityId]) -> Self {
        let mut all = Self::default();
        for &(id, world, from) in listeners {
            let listener = Listener::block(id, BlockPos::new(0, 0, 0));
            all.ears.set("a:b".to_owned(), world.to_owned(), listener);
            all.flights
                .insert(("a:b".to_owned(), id), Flight::sample(id, from));
        }
        all.strides.extend(walkers.iter().map(|&id| (id, 0.5)));
        all
    }

    /// The numbers of the listeners, those of the flights and the walkers.
    pub(crate) fn contents(&self) -> (Vec<u32>, Vec<u32>, Vec<EntityId>) {
        (
            self.ears.all.keys().map(|key| key.1).collect(),
            self.flights.keys().map(|key| key.1).collect(),
            self.strides.keys().copied().collect(),
        )
    }
}

#[cfg(test)]
impl Flight {
    fn sample(listener: u32, world: &str) -> Self {
        Self {
            world: world.to_owned(),
            fresh: false,
            due: 1,
            travels: 1,
            to: VibrationTarget::Block([0; 3]),
            heard: Heard {
                listener,
                vibration: Vibration::Step,
                position: [0.0; 3].into(),
                distance: 1.0,
                cause: None,
            },
        }
    }
}

impl Split for Ears {
    fn split(&mut self, part: &Part) -> Self {
        let Self { all, rooms } = self;
        Self {
            all: all
                .extract_if(.., |_, (world, _)| part.has_world(world))
                .collect(),
            rooms: rooms.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self { mut all, rooms } = other;
        self.all.append(&mut all);
        self.rooms.join(rooms);
    }
}
