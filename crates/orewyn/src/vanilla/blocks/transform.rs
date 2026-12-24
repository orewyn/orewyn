//! What an axe, a hoe, a shovel and honeycomb turn blocks into, by hand and, for honeycomb,
//! from a dispenser, as vanilla's `block_transformer/*.json`.
//!
//! `ponytail:` the rules of those files are written here by hand, and tests check them against
//! the files and in the world. Upgrade path: read the files, when a data pack changes them.

use orewyn_shared::world::behaviour::{Effect, Held, ItemUse, Pos, Side, Used, Vary};
use orewyn_shared::world::ticks::Reaction;

use super::families::{chest, growth};
use super::level::World;
use super::look;
use crate::vanilla::worldgen::features::State;

/// One change of a block.
#[derive(Clone, Copy)]
enum Change {
    Strip,
    Flatten,
    Till,
    /// Rooted dirt loses its roots.
    Uproot,
    Wax,
    Scrape,
    Unwax,
}

impl Change {
    /// The block that the change turns the block of the name into, for the changes that the
    /// name alone decides.
    fn named(self, name: &str) -> Option<String> {
        match self {
            // Only wood that can be stripped has a block of that name.
            Self::Strip => prefixed("stripped_", name),
            // Only copper has a block of that name.
            Self::Wax => prefixed("waxed_", name),
            Self::Scrape => growth::scraped(name),
            Self::Unwax => {
                let rest = name.strip_prefix("minecraft:waxed_")?;
                Some(format!("minecraft:{rest}"))
            }
            Self::Flatten | Self::Till | Self::Uproot => None,
        }
    }

    /// The state that the change turns the block at `pos` into, if it applies to it.
    fn state(self, w: &World<'_>, pos: Pos) -> Option<State> {
        let state = w.get(pos);
        let open = || w.tagged(w.get(Side::Up.from(pos)), "air");
        let into = |block| w.data.states.default_state(block);
        match self {
            Self::Flatten => (w.tagged(state, "turns_into_dirt_path") && open())
                .then(|| into("minecraft:dirt_path"))?,
            Self::Till if !open() => None,
            Self::Till if w.tagged(state, "turns_into_farmland") => into("minecraft:farmland"),
            Self::Till => {
                (w.name(state) == "minecraft:coarse_dirt").then(|| into("minecraft:dirt"))?
            }
            Self::Uproot => {
                (w.name(state) == "minecraft:rooted_dirt").then(|| into("minecraft:dirt"))?
            }
            _ => w.like(state, &self.named(w.name(state))?),
        }
    }

    /// Whether the change can be made by a click on the side of the block.
    const fn allows(self, side: Side) -> bool {
        !matches!((self, side), (Self::Flatten | Self::Till, Side::Down))
    }

    /// The level event of the particles.
    const fn particles(self) -> Option<i32> {
        match self {
            Self::Wax => Some(3003),
            Self::Unwax => Some(3004),
            Self::Scrape => Some(3005),
            Self::Strip | Self::Flatten | Self::Till | Self::Uproot => None,
        }
    }

    const fn sound(self) -> &'static str {
        match self {
            Self::Strip => "item.axe.strip",
            Self::Flatten => "item.shovel.flatten",
            Self::Till | Self::Uproot => "item.hoe.till",
            Self::Wax => "item.honeycomb.wax_on",
            Self::Unwax => "item.axe.wax_off",
            Self::Scrape => "item.axe.scrape",
        }
    }
}

fn prefixed(prefix: &str, name: &str) -> Option<String> {
    Some(format!(
        "minecraft:{prefix}{}",
        name.strip_prefix("minecraft:")?
    ))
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
    let state = change.state(w, pos)?;
    // Both halves of a double chest at once, so that neither sees a partner of another block.
    // A door's other half follows by its shape update.
    let other = other_half(w, pos).and_then(|p| Some((p, change.state(w, p)?)));
    let sound = w.data.sounds.named(change.sound(), 1.0, (1.0, Vary::No));
    let particles = change.particles().map(|event| Effect::Particles { event });
    Some(Reaction {
        blocks: std::iter::once((pos, state)).chain(other).collect(),
        effects: sound
            .map(Effect::Sound)
            .into_iter()
            .chain(particles)
            .map(|e| (pos, e))
            .chain(other.and_then(|(p, _)| Some((p, particles?))))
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

/// Honeycomb, an axe, a hoe or a shovel in the hand, used on a block.
pub(super) fn use_item(w: &World<'_>, used: &ItemUse<'_>) -> Used {
    let Some((pos, side, _)) = used.clicked else {
        return Used::NotMine;
    };
    let (changes, held): (&[Change], _) = if used.item == "minecraft:honeycomb" {
        (&[Change::Wax], Held::UseOne)
    } else if used.item.ends_with("_axe") {
        let changes = &[Change::Strip, Change::Scrape, Change::Unwax];
        (changes, Held::Damage(1))
    } else if used.item.ends_with("_hoe") {
        (&[Change::Till, Change::Uproot], Held::Damage(1))
    } else if used.item.ends_with("_shovel") {
        (&[Change::Flatten], Held::Damage(1))
    } else {
        return Used::NotMine;
    };
    if used.shielded {
        return Used::NotMine;
    }
    let mut allowed = changes.iter().filter(|c| c.allows(side));
    let done = allowed.find_map(|c| Some((*c, changed(w, pos, *c)?)));
    done.map_or(Used::NotMine, |(change, mut reaction)| {
        if matches!(change, Change::Uproot) {
            // The loot of `till/rooted_dirt`, out of the clicked face: a spill lands one above
            // the position that it names.
            let at = Side::Down.from(side.from(pos));
            reaction.spills = vec![(at, "minecraft:hanging_roots".to_owned())];
        }
        Used::Done { reaction, held }
    })
}

#[cfg(test)]
mod tests;
