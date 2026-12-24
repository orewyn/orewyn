//! What the `potion_contents` and `potion_duration_scale` components of an item hold.

use crate::model::EffectInstance;

/// The changed potion components of one item.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PotionContents {
    /// The potion, such as `minecraft:swiftness`.
    pub potion: Option<String>,
    /// Effects beside those of the potion.
    pub custom_effects: Vec<EffectInstance>,
    /// The RGB colour in place of that of the effects.
    pub custom_color: Option<u32>,
    /// What every duration is multiplied by, when the item changes it.
    pub duration_scale: Option<f32>,
}
