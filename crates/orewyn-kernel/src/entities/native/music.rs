//! The note blocks and jukeboxes that the mobs of a plugin hear
//! ([ADR-2518](../../../../../docs/adr/ADR-2518-the-mind-of-a-mob-runs-allays.md)).

use orewyn_shared::world::behaviour::{Effect, Pos};
use orewyn_shared::world::mobs::{JUKEBOX_RANGE, NOTE_RANGE};

use crate::kernel::blocks::effects::Cue;
use crate::kernel::tick::State;
use crate::kernel::vibrations::centre;

/// The most note blocks of one world that mobs hear in one tick.
const MOST_NOTES: usize = 256;

fn squared(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum()
}

/// The blocks of `all` within `range` of `ear`, the nearest first.
fn within(all: impl Iterator<Item = Pos>, ear: [f64; 3], range: f64) -> Vec<Pos> {
    let mut near: Vec<(f64, Pos)> = all
        .map(|at| (squared(centre(at), ear), at))
        .filter(|&(far, _)| far <= range * range)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    near.into_iter().map(|(_, at)| at).collect()
}

impl State {
    /// Keeps the note blocks that played for the next tick of the minds of their world.
    pub(crate) fn notes_played(&mut self, world: &str, cues: &[Cue]) {
        let mobs = self
            .chunks
            .get(world)
            .and_then(|c| c.providers.mobs.as_ref());
        if mobs.is_none_or(|m| m.remote().is_none()) {
            return;
        }
        let played = cues
            .iter()
            .filter(|c| matches!(c.effect, Effect::Record(_)));
        let notes = self.entities.notes.entry(world.to_owned()).or_default();
        let room = MOST_NOTES.saturating_sub(notes.len());
        notes.extend(played.map(|c| c.pos).take(room));
    }

    /// The nearest of `notes` that a mob at `ear` hears.
    pub(super) fn heard_note(&self, world: &str, notes: &[Pos], ear: [f64; 3]) -> Option<Pos> {
        let near = within(notes.iter().copied(), ear, f64::from(NOTE_RANGE));
        near.into_iter()
            .find(|&at| !self.muffled(world, centre(at), ear))
    }

    /// The nearest jukebox that plays within reach of a mob at `ear`.
    pub(super) fn playing_near(&self, world: &str, ear: [f64; 3]) -> Option<Pos> {
        let jukeboxes = self.chunks.get(world)?.live.jukeboxes.keys().copied();
        within(jukeboxes, ear, JUKEBOX_RANGE).first().copied()
    }
}
