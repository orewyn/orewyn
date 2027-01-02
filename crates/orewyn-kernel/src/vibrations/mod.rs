//! The vibrations of the worlds: what happens near a listener of a plugin reaches it
//! after one tick for each block, unless sneaking or wool keeps it quiet. A world with no
//! listener costs one lookup in an empty map
//! ([ADR-0677](../../../../docs/adr/ADR-0694-a-kernel-service-for-vibrations.md)).

mod ears;
mod emit;
pub(crate) mod line;
mod near;
mod split;
mod stride;

pub(crate) use near::centre;

use std::collections::BTreeMap;

use orewyn_shared::world::db;
use orewyn_shared::world::vibrations::Heard;

use self::ears::{Ears, Key};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::vibrations::EarChange;
use crate::kernel::{VIBRATIONS_SENDER, region::Position};
use crate::model::particles::{
    MAX_STYLES, ParticleBatch, ParticleData, ParticleDot, ParticleStyle, VibrationTarget,
};
use crate::model::{HostReply, PlayerCommand};

/// How far the travelling particle is seen.
const SEEN: f64 = 32.0;

/// Where a particle starts, where it goes and how long it flies.
type Sent = ([f64; 3], VibrationTarget, u32);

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

    /// Puts a listener of a test plugin into `world`.
    #[cfg(test)]
    pub(crate) fn listen(
        &mut self,
        world: &str,
        listener: orewyn_shared::world::vibrations::Listener,
    ) {
        self.ears.set("test".to_owned(), world.to_owned(), listener);
    }

    /// Forgets an entity that is gone.
    pub(crate) fn forget(&mut self, id: EntityId) {
        self.strides.remove(&id);
    }
}

impl State {
    /// Takes over what plugins did to their listeners in this tick.
    fn apply_listeners(&mut self) {
        for ((plugin, id), change) in self.worlds.take_ear_changes() {
            match change {
                EarChange::Set { world, listener } => {
                    self.vibrations.ears.set(plugin, world, listener);
                }
                EarChange::Remove => {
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
        // Those that were set in this tick go too.
        self.apply_listeners();
        let gone = self.vibrations.ears.drop_where(|_, w| w == world);
        self.vibrations.flights.retain(|_, f| f.world != world);
        self.worlds.forget_listeners(&gone, None);
    }

    /// Shows what set out in this tick, and tells the plugins what has arrived.
    pub(crate) fn tick_vibrations(&mut self) {
        self.apply_listeners();
        self.apply_emitted();
        if self.vibrations.flights.is_empty() {
            return;
        }
        let tick = self.tick;
        self.show_vibrations();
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

    /// Shows what set out since the last tick: in each world at most [`MAX_STYLES`]
    /// particles, as one batch for each player.
    fn show_vibrations(&mut self) {
        let mut shown: BTreeMap<String, Vec<Sent>> = BTreeMap::new();
        for flight in self.vibrations.flights.values_mut().filter(|f| f.fresh) {
            flight.fresh = false;
            let sent = shown.entry(flight.world.clone()).or_default();
            if sent.len() < MAX_STYLES {
                let ticks = u32::try_from(flight.travels).unwrap_or(u32::MAX).max(1);
                sent.push((flight.heard.position.into(), flight.to, ticks));
            }
        }
        for (world, sent) in shown {
            self.show_in(&world, &sent);
        }
    }

    /// The particles that fly from where vibrations were made to their listeners.
    fn show_in(&mut self, world: &str, sent: &[Sent]) {
        let mut batches = Vec::new();
        for &player in self.players.values() {
            let there = self.members.get(&player).is_some_and(|w| w == world);
            let at = self.activity.positions.get(&player).map(Position::block);
            if let Some(at) = at.filter(|_| there)
                && let Some(batch) = batch(at, sent)
            {
                batches.push((player, batch));
            }
        }
        for (player, batch) in batches {
            self.send_command(player, PlayerCommand::Particles(batch));
        }
    }
}

/// The particles of `sent` that a player at `at` sees.
fn batch(at: [f64; 3], sent: &[Sent]) -> Option<ParticleBatch> {
    let mut batch = ParticleBatch {
        styles: Vec::new(),
        dots: Vec::new(),
    };
    for &(position, to, ticks) in sent {
        let far = at.iter().zip(position).map(|(a, b)| (a - b).powi(2));
        if far.sum::<f64>() >= SEEN * SEEN {
            continue;
        }
        let Ok(style) = u8::try_from(batch.styles.len()) else {
            break;
        };
        batch.styles.push(ParticleStyle {
            name: "vibration".to_owned(),
            data: ParticleData::Vibration { to, ticks },
            force: false,
        });
        batch.dots.push(ParticleDot {
            style,
            position,
            motion: [0.0; 3],
        });
    }
    (!batch.dots.is_empty()).then_some(batch)
}
