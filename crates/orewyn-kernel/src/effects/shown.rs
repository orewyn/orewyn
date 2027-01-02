//! What the clients know about the effects of one player. It is compared and brought up to
//! date in place: only what a client has to be told of is copied.

use crate::kernel::combat::Living;
use crate::model::{Effect, EffectCommand, EffectInstance, Effects, INFINITE};

/// Vanilla sends a running effect again this often, so a client's count stays true.
const RESEND: i32 = 600;

#[derive(Debug, Default)]
pub(crate) struct Shown {
    /// In the order of [`Effect`], as [`Effects`] is.
    effects: Vec<Known>,
    absorption: f32,
}

/// What a client knows about one effect.
#[derive(Debug, Clone, Copy)]
struct Known {
    effect: Effect,
    amplifier: u8,
    duration: i32,
    ambient: bool,
    particles: bool,
    icon: bool,
}

impl Known {
    fn of(e: &EffectInstance) -> Self {
        Self {
            effect: e.effect,
            amplifier: e.amplifier,
            duration: e.duration,
            ambient: e.ambient,
            particles: e.particles,
            icon: e.icon,
        }
    }

    /// Whether the client has to be told about `now`.
    fn stale(self, now: &EffectInstance) -> bool {
        let flags = (self.amplifier, self.ambient, self.particles, self.icon);
        // The client counts down itself: only a jump is news.
        let jumped = if now.duration == INFINITE || self.duration == INFINITE {
            now.duration != self.duration
        } else {
            now.duration > self.duration || self.duration - now.duration > 1
        };
        let due = now.duration != self.duration && now.duration % RESEND == 0;
        flags != (now.amplifier, now.ambient, now.particles, now.icon) || jumped || due
    }
}

impl Shown {
    /// Whether `living` has no effect, the clients know of none and its yellow hearts
    /// are the ones that they know.
    pub(crate) fn holds_nothing_of(&self, living: &Living) -> bool {
        living.effects.is_empty()
            && self.effects.is_empty()
            && living.absorption.to_bits() == self.absorption.to_bits()
    }

    /// Takes over `now`. Returns what to hide and show, and the bits of the effects whose
    /// level the client did not know.
    pub(super) fn tell(&mut self, now: &Effects) -> (Vec<EffectCommand>, u64) {
        let mut news = Vec::new();
        let mut levels = 0;
        self.effects.retain(|known| {
            let stays = now.get(known.effect).is_some();
            if !stays {
                news.push(EffectCommand::Hide(known.effect));
                levels |= known.effect.bit();
            }
            stays
        });
        for e in now.iter() {
            let at = self.effects.binary_search_by_key(&e.effect, |k| k.effect);
            let known = at.ok().and_then(|i| self.effects.get_mut(i));
            if known.as_ref().is_none_or(|k| k.amplifier != e.amplifier) {
                levels |= e.effect.bit();
            }
            if known.as_ref().is_none_or(|k| k.stale(e)) {
                news.push(EffectCommand::Show(e.clone()));
            }
            match (known, at) {
                (Some(known), _) => *known = Known::of(e),
                (None, Err(index)) => self.effects.insert(index, Known::of(e)),
                (None, Ok(_)) => {}
            }
        }
        (news, levels)
    }

    /// The command for yellow hearts that the client does not know.
    pub(super) fn absorption(&mut self, now: f32) -> Option<EffectCommand> {
        let changed = now.to_bits() != self.absorption.to_bits();
        self.absorption = now;
        changed.then_some(EffectCommand::Absorption(now))
    }
}

#[cfg(test)]
mod tests;
