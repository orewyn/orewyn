//! What honeycomb and an axe do to copper, by hand and, for honeycomb, from a dispenser, as
//! vanilla's `block_transformer/honeycomb.json` and `axe.json`: a block turns into the one
//! named `waxed_`, the one without it, or the one a stage less weathered, with the same
//! properties.
//!
//! `ponytail:` the rules of those files are worked out from the names of the blocks, and a test
//! checks every one. Upgrade path: read the files, when a data pack changes them.

use orewyn_shared::world::behaviour::{Effect, Held, ItemUse, Pos, Used, Vary};
use orewyn_shared::world::ticks::Reaction;

use super::families::{chest, growth};
use super::level::World;
use super::look;

/// One change of a copper block.
#[derive(Clone, Copy)]
enum Change {
    Wax,
    Scrape,
    Unwax,
}

impl Change {
    /// The block that the change turns the block of the name into, if it applies to it.
    fn block(self, name: &str) -> Option<String> {
        match self {
            // Only copper has a block of that name.
            Self::Wax => Some(format!(
                "minecraft:waxed_{}",
                name.strip_prefix("minecraft:")?
            )),
            Self::Scrape => growth::scraped(name),
            Self::Unwax => {
                let rest = name.strip_prefix("minecraft:waxed_")?;
                Some(format!("minecraft:{rest}"))
            }
        }
    }

    /// The level event of the particles.
    const fn particles(self) -> i32 {
        match self {
            Self::Wax => 3003,
            Self::Unwax => 3004,
            Self::Scrape => 3005,
        }
    }

    const fn sound(self) -> &'static str {
        match self {
            Self::Wax => "item.honeycomb.wax_on",
            Self::Unwax => "item.axe.wax_off",
            Self::Scrape => "item.axe.scrape",
        }
    }
}

/// The other half of the double chest at `pos`.
fn other_half(w: &World<'_>, pos: Pos) -> Option<Pos> {
    let state = w.get(pos);
    let half = w.prop(state, "type");
    let facing = w.prop(state, "facing");
    matches!(half, "left" | "right").then(|| chest::joined(half, look::parse(facing)).from(pos))
}

/// The change of the block at `pos`, with its sound and particles.
fn changed(w: &World<'_>, pos: Pos, change: Change) -> Option<Reaction> {
    let turned = |pos| {
        let state = w.get(pos);
        w.like(state, &change.block(w.name(state))?)
    };
    let state = turned(pos)?;
    // Both halves of a double chest at once, so that neither sees a partner of another block.
    // A door's other half follows by its shape update.
    let other = other_half(w, pos).and_then(|p| Some((p, turned(p)?)));
    let sound = w.data.sounds.named(change.sound(), 1.0, (1.0, Vary::No));
    let particles = Effect::Particles {
        event: change.particles(),
    };
    Some(Reaction {
        blocks: std::iter::once((pos, state)).chain(other).collect(),
        effects: sound
            .map(Effect::Sound)
            .into_iter()
            .chain([particles])
            .map(|e| (pos, e))
            .chain(other.map(|(p, _)| (p, particles)))
            .collect(),
        ..Reaction::default()
    })
}

/// Honeycomb waxes the copper in front of a dispenser.
pub(super) fn dispense(w: &World<'_>, front: Pos) -> Used {
    changed(w, front, Change::Wax).map_or(Used::Refused, |reaction| Used::Done {
        reaction,
        held: Held::UseOne,
    })
}

/// Honeycomb or an axe in the hand, used on copper.
pub(super) fn use_item(w: &World<'_>, used: &ItemUse<'_>) -> Used {
    let Some((pos, ..)) = used.clicked else {
        return Used::NotMine;
    };
    let (changes, held): (&[Change], _) = if used.item == "minecraft:honeycomb" {
        (&[Change::Wax], Held::UseOne)
    } else if used.item.ends_with("_axe") {
        (&[Change::Scrape, Change::Unwax], Held::Damage(1))
    } else {
        return Used::NotMine;
    };
    if used.shielded {
        return Used::NotMine;
    }
    let reaction = changes.iter().find_map(|c| changed(w, pos, *c));
    reaction.map_or(Used::NotMine, |reaction| Used::Done { reaction, held })
}

#[cfg(test)]
mod tests;
