//! What vanilla's `TargetingConditions` and `getVisibilityPercent` of 26.4.1 say of one
//! mob that looks at one living entity.

use crate::model::GameMode;

/// An entity type whose head, worn, halves how far a mob of that type sees its wearer
/// (the `minecraft:mob_visibility` component of the vanilla heads).
const HEADS: [(&str, &[&str]); 4] = [
    ("skeleton_skull", &["skeleton"]),
    ("zombie_head", &["zombie"]),
    ("creeper_head", &["creeper"]),
    ("piglin_head", &["piglin", "piglin_brute"]),
];

/// The least distance at which a mob still sees what hardly shows.
const LEAST_REACH: f64 = 2.0;
/// How far vanilla's line of sight goes.
const SIGHT: f64 = 128.0;

/// How well a living entity shows.
#[derive(Debug, Clone, Default)]
pub(crate) struct Looks {
    pub sneaking: bool,
    pub invisible: bool,
    /// The worn pieces of armour, of the four.
    pub armor: u8,
    /// The item on its head, without `minecraft:`.
    pub head: Option<String>,
}

impl Looks {
    /// The share of its follow range at which a mob of the type `viewer` sees it.
    pub(crate) fn visibility(&self, viewer: &str) -> f64 {
        let mut seen = 1.0;
        if self.sneaking {
            seen *= 0.8;
        }
        if self.invisible {
            seen *= 0.7 * (f64::from(self.armor) / 4.0).max(0.1);
        }
        let hides = |&(head, from): &(&str, &[&str])| {
            self.head.as_deref() == Some(head) && from.contains(&viewer)
        };
        if HEADS.iter().any(hides) {
            seen *= 0.5;
        }
        seen
    }
}

/// Whether the targeting of a mob can take an entity at all: a spectator it never does,
/// and an armour stand not while it is invisible.
pub(crate) fn can_be_seen(mode: Option<GameMode>, kind: &str, looks: &Looks) -> bool {
    mode != Some(GameMode::Spectator) && !(kind == "armor_stand" && looks.invisible)
}

/// Whether a mob may attack it: a creative player takes no damage.
///
/// `ponytail:` every world plays on normal difficulty, so none is spared as in peaceful,
/// and what one species never attacks is up to its mob.
pub(crate) fn can_be_attacked(mode: Option<GameMode>) -> bool {
    mode != Some(GameMode::Creative)
}

/// Whether an entity this far off is in range. `shows` is its visibility, or `None` for
/// the attack target of the mob, whose visibility vanilla does not test.
pub(crate) fn in_range(distance_squared: f64, follow_range: f64, shows: Option<f64>) -> bool {
    let reach = (follow_range * shows.unwrap_or(1.0)).max(LEAST_REACH);
    distance_squared <= reach * reach
}

/// Whether the eyes are near enough for a line of sight.
pub(crate) fn in_sight(from: [f64; 3], to: [f64; 3]) -> bool {
    squared(from, to) <= SIGHT * SIGHT
}

/// The squared distance between two points.
pub(crate) fn squared(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]) * (a[i] - b[i])).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_hides_a_target_shortens_how_far_it_is_seen() {
        let mut looks = Looks::default();
        assert!((looks.visibility("zombie") - 1.0).abs() < 1e-9);
        looks.sneaking = true;
        looks.head = Some("zombie_head".to_owned());
        assert!((looks.visibility("zombie") - 0.4).abs() < 1e-9);
        assert!((looks.visibility("skeleton") - 0.8).abs() < 1e-9);
        looks = Looks {
            invisible: true,
            ..Looks::default()
        };
        assert!((looks.visibility("zombie") - 0.07).abs() < 1e-9);
        looks.armor = 4;
        assert!((looks.visibility("zombie") - 0.7).abs() < 1e-9);
    }

    #[test]
    fn a_mob_sees_two_blocks_whatever_hides() {
        assert!(in_range(3.9, 16.0, Some(0.07)));
        assert!(!in_range(4.1, 16.0, Some(0.07)));
        assert!(in_range(255.0, 16.0, None));
    }
}
