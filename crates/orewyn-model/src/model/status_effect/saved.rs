//! Effects, from and to what a saved entity keeps.

use orewyn_shared::world::SavedEffect;

use super::{Effect, EffectInstance};

impl From<&EffectInstance> for SavedEffect {
    fn from(e: &EffectInstance) -> Self {
        Self {
            effect: e.effect.name().to_owned(),
            amplifier: e.amplifier,
            duration: e.duration,
            ambient: e.ambient,
            particles: e.particles,
            icon: e.icon,
            hidden: e.hidden.as_deref().map(|h| Box::new(h.into())),
        }
    }
}

impl EffectInstance {
    /// The effect that `saved` keeps; `None` for a name that vanilla does not know.
    #[must_use]
    pub fn of_saved(saved: &SavedEffect) -> Option<Self> {
        let effect = Effect::from_name(&saved.effect)?;
        let mut out = Self::new(effect, saved.amplifier, saved.duration);
        out.ambient = saved.ambient;
        out.particles = saved.particles;
        out.icon = saved.icon;
        let hidden = saved.hidden.as_deref().and_then(Self::of_saved);
        out.hidden = hidden.map(Box::new);
        Some(out)
    }
}
