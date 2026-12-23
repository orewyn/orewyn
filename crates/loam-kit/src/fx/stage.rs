//! The effects that are running, ticked once a tick.

use alloc::vec::Vec;

use super::{Anchor, Effect, Frame};

/// The most effects a stage runs at once.
pub const MAX_PLAYING: usize = 1024;

/// A running effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EffectId(u64);

#[derive(Debug, Clone, PartialEq)]
struct Playing {
    id: EffectId,
    effect: Effect,
    anchor: Anchor,
    since: u64,
}

/// The effects that a plugin is playing. Keep one in the plugin, call
/// [`Stage::tick`] every tick and show each frame to the players near it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stage {
    playing: Vec<Playing>,
    next: u64,
}

impl Stage {
    /// An empty stage.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            playing: Vec::new(),
            next: 0,
        }
    }

    /// Plays an effect from tick `now` (`ctx.tick()`). Returns `None` when
    /// [`MAX_PLAYING`] effects already run.
    pub fn play(&mut self, effect: Effect, anchor: Anchor, now: u64) -> Option<EffectId> {
        if self.playing.len() >= MAX_PLAYING {
            return None;
        }
        self.next += 1;
        let id = EffectId(self.next);
        self.playing.push(Playing {
            id,
            effect,
            anchor,
            since: now,
        });
        Some(id)
    }

    /// Moves a running effect, to follow a player or a projectile.
    pub fn move_to(&mut self, id: EffectId, anchor: Anchor) {
        if let Some(p) = self.playing.iter_mut().find(|p| p.id == id) {
            p.anchor = anchor;
        }
    }

    /// Stops an effect.
    pub fn stop(&mut self, id: EffectId) {
        self.playing.retain(|p| p.id != id);
    }

    /// Whether an effect still runs.
    #[must_use]
    pub fn is_playing(&self, id: EffectId) -> bool {
        self.playing.iter().any(|p| p.id == id)
    }

    /// The frame of every effect at tick `now`, with where it is, in the
    /// order the effects were started. Effects that are over are removed.
    pub fn tick(&mut self, now: u64) -> Vec<(Anchor, Frame)> {
        let age = |p: &Playing| u32::try_from(now.saturating_sub(p.since)).unwrap_or(u32::MAX);
        self.playing
            .retain(|p| p.effect.length().is_none_or(|end| age(p) < end));
        self.playing
            .iter()
            .map(|p| (p.anchor, p.effect.frame(age(p), &p.anchor)))
            .filter(|(_, frame)| !frame.is_empty())
            .collect()
    }
}
