//! Which powers a pyramid of a height allows, and what a beacon gives with them.

use crate::model::{Effect, EffectInstance};

/// The powers by the layers that they need: `POWERS[n]` needs `n + 1`.
const POWERS: [&[Effect]; 4] = [
    &[Effect::Speed, Effect::Haste],
    &[Effect::Resistance, Effect::JumpBoost],
    &[Effect::Strength],
    &[Effect::Regeneration],
];

/// The layers that a power needs: 0 for none, more than any pyramid for no beacon power.
fn needs(power: Option<Effect>) -> u8 {
    let Some(power) = power else { return 0 };
    let layer = (1..).zip(POWERS).find(|(_, p)| p.contains(&power));
    layer.map_or(u8::MAX, |(layers, _)| layers)
}

/// Vanilla's rules for a choice: the second power needs a full pyramid and is regeneration
/// or the first power again, and regeneration is never the first.
pub(crate) fn allowed(primary: Option<Effect>, secondary: Option<Effect>, levels: u8) -> bool {
    let (first, second) = (needs(primary), needs(secondary));
    (secondary.is_none() || levels >= 4)
        && first <= levels
        && second <= levels
        && first < 4
        && (second == 0 || second == 4 || secondary == primary)
}

/// The effects that a beacon with a pyramid of `levels` layers gives each time.
pub(super) fn effects(
    levels: u8,
    primary: Option<Effect>,
    secondary: Option<Effect>,
) -> Vec<EffectInstance> {
    let Some(first) = primary.filter(|_| levels > 0) else {
        return Vec::new();
    };
    let duration = (9 + i32::from(levels) * 2) * 20;
    let give = |effect, amplifier| EffectInstance {
        ambient: true,
        ..EffectInstance::new(effect, amplifier, duration)
    };
    let full = levels >= 4;
    let doubled = full && secondary == primary;
    let mut out = vec![give(first, u8::from(doubled))];
    if let Some(second) = secondary.filter(|_| full && !doubled) {
        out.push(give(second, 0));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pyramid_allows_the_powers_of_its_layers() {
        let (speed, strength) = (Some(Effect::Speed), Some(Effect::Strength));
        let regeneration = Some(Effect::Regeneration);
        assert!(allowed(speed, None, 1));
        assert!(!allowed(strength, None, 2));
        assert!(allowed(strength, None, 3));
        assert!(!allowed(regeneration, None, 4));
        assert!(!allowed(speed, regeneration, 3));
        assert!(allowed(speed, regeneration, 4));
        assert!(allowed(speed, speed, 4));
        assert!(!allowed(speed, strength, 4));
        assert!(!allowed(Some(Effect::Poison), None, 4));
    }

    #[test]
    fn a_full_pyramid_doubles_the_first_power_or_adds_the_second() {
        let speed = Some(Effect::Speed);
        let doubled = effects(4, speed, speed);
        assert_eq!(doubled.len(), 1);
        assert_eq!((doubled[0].amplifier, doubled[0].duration), (1, 340));
        let both = effects(4, speed, Some(Effect::Regeneration));
        assert_eq!(both.iter().map(|e| e.amplifier).collect::<Vec<_>>(), [0, 0]);
        assert_eq!(effects(1, speed, None)[0].duration, 220);
        assert!(effects(0, speed, None).is_empty());
    }
}
