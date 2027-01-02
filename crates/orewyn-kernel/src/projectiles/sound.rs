//! The sounds of throws and hits, and where the eyes of the one who throws are.

use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::tick::world::Held;
use crate::model::{NamedSound, PlayerCommand, SoundCategory, SoundFrom};

/// How far a sound of volume 1 or less carries.
const SOUND_RANGE: f64 = 16.0;

impl State {
    /// How high the eyes of a player are over its feet.
    pub(super) fn eyes_of(&self, player: EntityId) -> f64 {
        let sneaking = self.bodies.get(&player).is_some_and(|b| b.stance.sneaking);
        if sneaking { 1.27 } else { 1.62 }
    }

    /// Plays a vanilla sound to one player, where it stands.
    /// The part of a world does not hold where a player elsewhere is, so theirs waits until
    /// the step ends.
    pub(super) fn sound_to(&mut self, player: EntityId, name: &str) {
        match self.world_without(player) {
            Some(world) => self.at_step_end(&world, Held::SoundTo(player, name.to_owned())),
            None => self.ring(player, name),
        }
    }

    /// [`Self::sound_to`] for a player whose tables are here.
    pub(crate) fn ring(&mut self, player: EntityId, name: &str) {
        let Some(at) = self.activity.positions.get(&player).map(Position::block) else {
            return;
        };
        let sound = NamedSound {
            name: name.to_owned(),
            category: SoundCategory::Player,
            volume: 1.0,
            pitch: 1.0,
            seed: 0,
        };
        self.send_command(player, PlayerCommand::Sound(SoundFrom::Place(at), sound));
    }

    /// Plays a vanilla sound at `at` to the players of `world` who are near enough.
    pub(crate) fn sound_near(
        &mut self,
        world: &str,
        at: [f64; 3],
        name: &str,
        category: SoundCategory,
        loudness: (f32, f32),
    ) {
        self.sound_near_but(None, world, at, name, category, loudness);
    }

    /// [`State::sound_near`], but not to `except`, whose client played it already.
    pub(crate) fn sound_near_but(
        &mut self,
        except: Option<EntityId>,
        world: &str,
        at: [f64; 3],
        name: &str,
        category: SoundCategory,
        (volume, pitch): (f32, f32),
    ) {
        let range = SOUND_RANGE * f64::from(volume.max(1.0));
        let sound = sound(at, name, category, (volume, pitch));
        for player in self.players_near(except, world, at, range) {
            let from = SoundFrom::Place(at);
            self.send_command(player, PlayerCommand::Sound(from, sound.clone()));
        }
    }

    /// Plays a vanilla sound that follows the player `source`, to the others within `range`
    /// blocks of it: its own client plays it itself.
    pub(crate) fn sound_of_player(
        &mut self,
        source: EntityId,
        name: &str,
        category: SoundCategory,
        range: f32,
    ) {
        let Some(uuid) = self.uuid_of(source) else {
            return;
        };
        let at = self.activity.positions.get(&source).map(Position::block);
        let (Some(at), Some(world)) = (at, self.members.get(&source)) else {
            return;
        };
        // Vanilla's volume for a range, which carries at least as far as volume 1.
        let volume = f64::from(range) / SOUND_RANGE;
        let reach = f64::from(range).max(SOUND_RANGE);
        let listeners = self.players_near(Some(source), world, at, reach);
        #[allow(clippy::cast_possible_truncation, reason = "a small volume")]
        let sound = sound(at, name, category, (volume as f32, 1.0));
        for player in listeners {
            let from = SoundFrom::Entity(uuid);
            self.send_command(player, PlayerCommand::Sound(from, sound.clone()));
        }
    }

    /// The players of `world` within `range` of `at`, but not `except`.
    pub(super) fn players_near(
        &self,
        except: Option<EntityId>,
        world: &str,
        at: [f64; 3],
        range: f64,
    ) -> Vec<EntityId> {
        let near = |p: &EntityId| {
            let there = self.members.get(p).is_some_and(|w| w == world);
            let from = self.activity.positions.get(p).map(Position::block);
            there
                && except != Some(*p)
                && from.is_some_and(|f| {
                    f.iter().zip(at).map(|(a, b)| (a - b).powi(2)).sum::<f64>() < range * range
                })
        };
        self.players.values().copied().filter(near).collect()
    }
}

/// A sound at `at`, whose seed comes from the place, so that a replay agrees.
fn sound(
    at: [f64; 3],
    name: &str,
    category: SoundCategory,
    (volume, pitch): (f32, f32),
) -> NamedSound {
    let [x, y, z] = at.map(f64::to_bits);
    NamedSound {
        name: name.to_owned(),
        category,
        volume,
        pitch,
        seed: crate::model::hash_bytes(&[x, y, z].map(u64::to_le_bytes).concat()).cast_signed(),
    }
}
