//! What an axe, a hoe and a shovel turn blocks into by hand, as vanilla's
//! `block_transformer/*.json`.
//!
//! `ponytail:` the rules of those files are written here by hand, and tests check them against
//! the files and in the world. Upgrade path: read the files, when a data pack changes them.

use orewyn_shared::world::behaviour::{Effect, Held, ItemUse, Pos, Side, Used};
use orewyn_shared::world::ticks::Reaction;

use super::level::World;
use crate::vanilla::worldgen::features::State;

/// One change of a block.
#[derive(Clone, Copy)]
enum Change {
    Strip,
    Flatten,
    Till,
    /// Rooted dirt loses its roots.
    Uproot,
}

impl Change {
    /// The block that the change turns the block of the name into, for the changes that the
    /// name alone decides.
    fn named(self, name: &str) -> Option<String> {
        match self {
            // Only wood that can be stripped has a block of that name.
            Self::Strip => prefixed("stripped_", name),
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
            Self::Strip => w.like(state, &self.named(w.name(state))?),
        }
    }

    /// Whether the change can be made by a click on the side of the block.
    const fn allows(self, side: Side) -> bool {
        !matches!((self, side), (Self::Flatten | Self::Till, Side::Down))
    }

    const fn sound(self) -> &'static str {
        match self {
            Self::Strip => "item.axe.strip",
            Self::Flatten => "item.shovel.flatten",
            Self::Till | Self::Uproot => "item.hoe.till",
        }
    }
}

fn prefixed(prefix: &str, name: &str) -> Option<String> {
    Some(format!(
        "minecraft:{prefix}{}",
        name.strip_prefix("minecraft:")?
    ))
}

/// The change of the block at `pos`, with its sound.
fn changed(w: &World<'_>, pos: Pos, change: Change) -> Option<Reaction> {
    let state = change.state(w, pos)?;
    let sound = w.sound(change.sound());
    Some(Reaction {
        blocks: vec![(pos, state)],
        effects: sound.map(|s| (pos, Effect::Sound(s))).into_iter().collect(),
        ..Reaction::default()
    })
}

/// An axe, a hoe or a shovel in the hand, used on a block.
pub(super) fn use_item(w: &World<'_>, used: &ItemUse<'_>) -> Used {
    let Some((pos, side, _)) = used.clicked else {
        return Used::NotMine;
    };
    let changes: &[Change] = if used.item.ends_with("_axe") {
        &[Change::Strip]
    } else if used.item.ends_with("_hoe") {
        &[Change::Till, Change::Uproot]
    } else if used.item.ends_with("_shovel") {
        &[Change::Flatten]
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
        let held = Held::Damage(1);
        Used::Done { reaction, held }
    })
}

#[cfg(test)]
mod tests;
