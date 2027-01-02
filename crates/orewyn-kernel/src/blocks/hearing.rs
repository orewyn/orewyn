//! Who hears what: the player who is left out, and the sounds that go by their name.

use super::effects::SOUND_RANGE;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{NamedSound, PlayerCommand, SoundFrom};

impl State {
    /// Nobody hears, or sees break, what a player that they do not see does, and that player
    /// has it from their own client.
    pub(crate) fn left_out(&self, listener: EntityId, actor: Option<EntityId>) -> bool {
        actor.is_some_and(|actor| actor == listener || !self.sees_entity(listener, actor))
    }

    /// Sends a sound that goes by its name to the players who are near enough to hear it.
    pub(crate) fn play_named(&mut self, world: &str, at: [f64; 3], sound: &NamedSound) {
        self.play_named_except(world, at, sound, None);
    }

    /// As [`Self::play_named`], but not for `except` and those who do not see them.
    pub(crate) fn play_named_except(
        &mut self,
        world: &str,
        at: [f64; 3],
        sound: &NamedSound,
        except: Option<EntityId>,
    ) {
        let range = SOUND_RANGE * f64::from(sound.volume.max(1.0));
        let near: Vec<EntityId> = self
            .activity
            .positions
            .iter()
            .filter(|(e, p)| {
                let (dx, dy, dz) = (p.x - at[0], p.y - at[1], p.z - at[2]);
                self.members.get(e).is_some_and(|w| w == world)
                    && dx * dx + dy * dy + dz * dz < range * range
                    && !self.left_out(**e, except)
            })
            .map(|(&e, _)| e)
            .collect();
        for listener in near {
            let command = PlayerCommand::Sound(SoundFrom::Place(at), sound.clone());
            self.send_command(listener, command);
        }
    }
}
