//! The vibrations of the worlds: what happens near a listener of a plugin reaches it
//! after one tick for each block, unless sneaking or wool keeps it quiet. A world with no
//! listener costs one lookup in an empty map
//! ([ADR-0677](../../../../docs/adr/ADR-0685-a-kernel-service-for-vibrations.md)).

mod ears;
mod emit;
mod line;
mod stride;

pub(crate) use emit::centre;

use std::collections::BTreeMap;

use orewyn_shared::world::db;
use orewyn_shared::world::vibrations::Heard;

use self::ears::{Ears, Key};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::vibrations::EarChange;
use crate::kernel::{VIBRATIONS_SENDER, region::Position};
use crate::model::particles::{
    ParticleBatch, ParticleData, ParticleDot, ParticleStyle, VibrationTarget,
};
use crate::model::{HostReply, PlayerCommand};

/// How far the travelling particle is seen.
const SEEN: f64 = 32.0;

/// A vibration on its way to one listener, which hears no other while it travels.
#[derive(Debug)]
struct Flight {
    world: String,
    /// Made since the last pass, so it has not been shown and a better one may take
    /// its place.
    fresh: bool,
    /// The tick in which it arrives.
    due: u64,
    /// How many ticks it travels.
    travels: u64,
    to: VibrationTarget,
    heard: Heard,
}

/// The listeners and what travels to them.
#[derive(Debug, Default)]
pub(crate) struct Vibrations {
    ears: Ears,
    flights: BTreeMap<Key, Flight>,
    /// How far each walker is toward its next step.
    strides: BTreeMap<EntityId, f64>,
}

impl Vibrations {
    /// Whether nothing in `world` listens, so that nothing needs to be worked out.
    pub(crate) fn quiet(&self, world: &str) -> bool {
        !self.ears.rooms.contains_key(world)
    }

    /// Forgets an entity that is gone.
    pub(crate) fn forget(&mut self, id: EntityId) {
        self.strides.remove(&id);
    }
}

impl State {
    /// Takes over what plugins did to their listeners in this tick.
    fn apply_listeners(&mut self) {
        for (plugin, change) in self.worlds.take_ear_changes() {
            match change {
                EarChange::Set { world, listener } => {
                    self.vibrations.ears.set(plugin, world, listener);
                }
                EarChange::Remove { id } => {
                    let key = (plugin, id);
                    self.vibrations.ears.remove(&key);
                    self.vibrations.flights.remove(&key);
                }
            }
        }
    }

    /// Takes away the listeners of a plugin that is removed.
    pub(crate) fn drop_listeners_of(&mut self, plugin: &str) {
        let ears = &mut self.vibrations.ears;
        ears.drop_where(|(owner, _), _| owner == plugin);
        self.vibrations.flights.retain(|(o, _), _| o != plugin);
        self.worlds.forget_listeners(&[], Some(plugin));
    }

    /// Takes away the listeners of a world that unloads.
    pub(crate) fn drop_listeners_in(&mut self, world: &str) {
        let gone = self.vibrations.ears.drop_where(|_, w| w == world);
        self.vibrations.flights.retain(|_, f| f.world != world);
        self.worlds.forget_listeners(&gone, None);
    }

    /// Shows what set out in this tick, and tells the plugins what has arrived.
    pub(crate) fn tick_vibrations(&mut self) {
        self.apply_listeners();
        if self.vibrations.flights.is_empty() {
            return;
        }
        let tick = self.tick;
        let new = self.vibrations.flights.values_mut().filter(|f| f.fresh);
        let shown: Vec<_> = new
            .map(|f| {
                f.fresh = false;
                (f.world.clone(), f.heard.position, f.to, f.travels)
            })
            .collect();
        for (world, from, to, ticks) in shown {
            self.show_vibration(&world, from, to, ticks);
        }
        let mut arrived: BTreeMap<String, Vec<Heard>> = BTreeMap::new();
        self.vibrations.flights.retain(|(plugin, _), flight| {
            let due = flight.due <= tick;
            if due {
                let heard = arrived.entry(plugin.clone()).or_default();
                heard.push(flight.heard.clone());
            }
            !due
        });
        for (plugin, heard) in arrived {
            let reply = HostReply {
                plugin,
                ticket: tick,
                bytes: db::encode(&heard),
            };
            self.host_reply(VIBRATIONS_SENDER, reply);
        }
    }

    /// The particle that flies from where a vibration was made to its listener.
    fn show_vibration(&mut self, world: &str, from: [f64; 3], to: VibrationTarget, ticks: u64) {
        let near: Vec<EntityId> = self
            .players
            .values()
            .copied()
            .filter(|p| {
                let there = self.members.get(p).is_some_and(|w| w == world);
                let at = self.activity.positions.get(p).map(Position::block);
                there
                    && at.is_some_and(|at| {
                        let far = at.iter().zip(from).map(|(a, b)| (a - b).powi(2));
                        far.sum::<f64>() < SEEN * SEEN
                    })
            })
            .collect();
        let ticks = u32::try_from(ticks).unwrap_or(u32::MAX).max(1);
        for player in near {
            let style = ParticleStyle {
                name: "vibration".to_owned(),
                data: ParticleData::Vibration { to, ticks },
                force: false,
            };
            let dot = ParticleDot {
                style: 0,
                position: from,
                motion: [0.0; 3],
            };
            let batch = ParticleBatch {
                styles: vec![style],
                dots: vec![dot],
            };
            self.send_command(player, PlayerCommand::Particles(batch));
        }
    }
}
