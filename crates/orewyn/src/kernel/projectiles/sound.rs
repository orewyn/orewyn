//! The sounds of throws and hits, and where the eyes of the one who throws are.

use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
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
    pub(super) fn sound_to(&mut self, player: EntityId, name: &str) {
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
        let near = |p: &EntityId| {
            let there = self.members.get(p).is_some_and(|w| w == world);
            let from = self.activity.positions.get(p).map(Position::block);
            there
                && except != Some(*p)
                && from.is_some_and(|f| {
                    f.iter().zip(at).map(|(a, b)| (a - b).powi(2)).sum::<f64>() < range * range
                })
        };
        let listeners: Vec<EntityId> = self.players.values().copied().filter(near).collect();
        let [x, y, z] = at.map(f64::to_bits);
        let sound = NamedSound {
            name: name.to_owned(),
            category,
            volume,
            pitch,
            seed: crate::model::hash_bytes(&[x, y, z].map(u64::to_le_bytes).concat()).cast_signed(),
        };
        for player in listeners {
            let from = SoundFrom::Place(at);
            self.send_command(player, PlayerCommand::Sound(from, sound.clone()));
        }
    }
}
