//! Which powers a pyramid of a height allows.

use crate::model::Effect;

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
}
