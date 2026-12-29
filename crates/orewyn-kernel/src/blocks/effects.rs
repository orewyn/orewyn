//! What players hear and see of the changes of a tick, sent after the blocks
//! ([worlds](../../../../docs/design/worlds.md#sounds-and-block-effects)).

use orewyn_shared::world::game_rules::GLOBAL_SOUND_EVENTS;
use std::collections::BTreeMap;

use crate::model::{NamedSound, PlayerCommand, SoundFrom, WorldEffect};
use orewyn_shared::world::behaviour::{
    BlockView, END_PORTAL, Effect, JUKEBOX_PLAY, JUKEBOX_STOP, Pos,
};
use orewyn_shared::world::ticks::TickRandom;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// How far a level event or a block event carries.
const EVENT_RANGE: f64 = 64.0;
/// How far a sound of volume 1 or less carries; a louder one carries this many times its volume.
const SOUND_RANGE: f64 = 16.0;
/// How far a particle is shown, as in vanilla.
const PARTICLE_RANGE: f64 = 32.0;

/// One effect that waits for the end of the tick.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Cue {
    pub pos: Pos,
    /// Where a sound comes from.
    pub at: [f64; 3],
    pub effect: Effect,
    /// The player who caused it and whose client has played it already.
    pub except: Option<EntityId>,
    /// As [`WorldEffect::lasts`].
    pub lasts: bool,
}

impl Cue {
    /// An effect from the middle of the block at `pos`, for everyone near.
    pub(crate) fn new(pos: Pos, effect: Effect) -> Self {
        let at = pos.map(|v| f64::from(v) + 0.5);
        Self {
            pos,
            at,
            effect,
            except: None,
            lasts: matches!(
                effect,
                Effect::Level {
                    event: JUKEBOX_PLAY | JUKEBOX_STOP,
                    ..
                }
            ),
        }
    }

    /// What it does stays on the client until a later effect undoes it.
    pub(crate) const fn lasting(mut self) -> Self {
        self.lasts = true;
        self
    }

    /// The player who makes or causes it, left out where their client has played it: a
    /// sound of theirs and the particles of their tool, but no level event or block event.
    pub(crate) fn by(self, actor: Option<EntityId>) -> Self {
        let heard = matches!(
            self.effect,
            Effect::Sound(_) | Effect::PlayerSound(_) | Effect::Particles { .. }
        );
        self.except(actor.filter(|_| heard))
    }

    /// Without the client of `player`.
    pub(crate) const fn except(mut self, player: Option<EntityId>) -> Self {
        self.except = player;
        self
    }

    /// Vanilla's test: closer than the range to where it happens.
    fn carries_to(&self, [x, y, z]: [f64; 3]) -> bool {
        let (from, range) = match self.effect {
            Effect::Sound(s) | Effect::Record(s) | Effect::PlayerSound(s) => {
                (self.at, SOUND_RANGE * f64::from(s.volume.max(1.0)))
            }
            Effect::Level { .. } | Effect::Particles { .. } | Effect::Block { .. } => {
                (self.pos.map(f64::from), EVENT_RANGE)
            }
            Effect::Trail { .. } => (self.at, PARTICLE_RANGE),
        };
        let (dx, dy, dz) = (x - from[0], y - from[1], z - from[2]);
        dx * dx + dy * dy + dz * dz < range * range
    }
}

impl State {
    /// Sends a sound that goes by its name to the players who are near enough to hear it.
    pub(crate) fn play_named(&mut self, world: &str, at: [f64; 3], sound: &NamedSound) {
        let range = SOUND_RANGE * f64::from(sound.volume.max(1.0));
        let near: Vec<EntityId> = self
            .activity
            .positions
            .iter()
            .filter(|(e, p)| {
                let (dx, dy, dz) = (p.x - at[0], p.y - at[1], p.z - at[2]);
                self.members.get(e).is_some_and(|w| w == world)
                    && dx * dx + dy * dy + dz * dz < range * range
            })
            .map(|(&e, _)| e)
            .collect();
        for listener in near {
            let command = PlayerCommand::Sound(SoundFrom::Place(at), sound.clone());
            self.send_command(listener, command);
        }
    }

    /// Sends the effects of one world to the players who see or hear them.
    pub(crate) fn play(&mut self, world: &str, cues: Vec<Cue>) {
        if cues.is_empty() {
            return;
        }
        let here: BTreeMap<EntityId, [f64; 3]> = self
            .members
            .iter()
            .filter_map(|(e, w)| {
                let p = self.activity.positions.get(e)?;
                (w == world).then_some((*e, [p.x, p.y, p.z]))
            })
            .collect();
        self.notes_played(world, &cues);
        let global = self.rules_of(world).bool(GLOBAL_SOUND_EVENTS);
        for (nth, mut cue) in (0_u64..).zip(cues) {
            self.sound_out(&mut cue, nth, &here);
            // An end portal that opens is heard in every world, unless the rule of its
            // world says otherwise.
            let opens = matches!(
                cue.effect,
                Effect::Level {
                    event: END_PORTAL,
                    ..
                }
            );
            let everywhere = global && opens;
            let listeners: Vec<EntityId> = if everywhere {
                self.players.values().copied().collect()
            } else {
                let near = here.iter().filter(|(_, at)| cue.carries_to(**at));
                near.map(|(e, _)| *e).collect()
            };
            for player in listeners {
                // Nobody hears, or sees break, what a player that they do not see does.
                let unseen = cue
                    .except
                    .is_some_and(|actor| !self.sees_entity(player, actor));
                if cue.except != Some(player) && !unseen {
                    let effect = WorldEffect {
                        pos: cue.pos,
                        at: cue.at,
                        effect: cue.effect,
                        global: everywhere,
                        lasts: cue.lasts,
                    };
                    self.send_command(player, PlayerCommand::Effect(effect));
                }
            }
        }
    }

    /// Settles what only the end of the tick knows of a sound: its pitch, and where the
    /// player who makes it stands.
    fn sound_out(&self, cue: &mut Cue, nth: u64, here: &BTreeMap<EntityId, [f64; 3]>) {
        let [x, y, z] = cue.pos.map(|v| i64::from(v).cast_unsigned());
        let mut random = TickRandom::new(&[self.tick, x, y, z, nth]);
        match &mut cue.effect {
            Effect::Sound(s) | Effect::Record(s) => *s = s.rolled(&mut random),
            Effect::PlayerSound(s) => {
                *s = s.rolled(&mut random);
                if let Some(&at) = cue.except.and_then(|e| here.get(&e)) {
                    cue.at = at;
                }
            }
            Effect::Level { .. }
            | Effect::Particles { .. }
            | Effect::Block { .. }
            | Effect::Trail { .. } => {}
        }
    }

    /// A container's lid opens or closes, with `viewers` players who have it open now: the block
    /// events of each of its blocks and one sound between them.
    pub(crate) fn move_lid(&mut self, world: &str, at: &[Pos], viewers: usize, open: bool) {
        // Only the first and the last viewer move and sound the lid; the count follows each.
        let edge = viewers == usize::from(open);
        let param = u8::try_from(viewers).unwrap_or(u8::MAX);
        // Each half of a double chest counts the players of every screen that shows it.
        let counts: Vec<u32> = at
            .iter()
            .map(|&pos| u32::try_from(self.openers(world, pos)).unwrap_or(u32::MAX))
            .collect();
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        let mut sound = None;
        for (&pos, &count) in at.iter().zip(&counts) {
            if count == 0 {
                chunks.live.openers.remove(&pos);
            } else {
                chunks.live.openers.insert(pos, count);
            }
            // A trapped chest tells its neighbours of each player.
            if let Some(state) = chunks.state(pos) {
                let mut editor = super::write::Editor::new(&mut *chunks, &mut *changed);
                editor.live(state, |live, level| live.openers_changed(level, pos));
            }
            let lid = chunks
                .state(pos)
                .and_then(|s| chunks.behaviour(s)?.lid(s, open));
            let Some(lid) = lid else {
                continue;
            };
            if let Some(block) = lid.event {
                let effect = Effect::Block {
                    action: 1,
                    param,
                    block,
                };
                changed.cues.push(Cue::new(pos, effect).lasting());
            }
            if edge && let Some(state) = lid.state {
                let mut editor = super::write::Editor::new(&mut *chunks, &mut *changed);
                editor.set(pos, state, true);
            }
            sound = sound.or(lid.sound);
        }
        if let (true, Some(sound), Some(&first)) = (edge, sound, at.first()) {
            let mut cue = Cue::new(first, Effect::Sound(sound));
            let last = at.last().copied().unwrap_or(first);
            for (place, (a, b)) in cue.at.iter_mut().zip(first.iter().zip(last)) {
                *place += f64::from(b - a) / 2.0;
            }
            changed.cues.push(cue);
        }
    }
}

impl crate::kernel::chunks::WorldChunks {
    /// Whether the block at `pos` was opened as a container with a lid.
    pub(crate) fn counts_openers(&self, pos: Pos) -> bool {
        self.live.openers.contains_key(&pos)
    }
}
