//! The names of worlds in a player file: on disk a world of the save has vanilla's dimension
//! name, in memory its world ID
//! ([ADR-3761](../../../../docs/adr/ADR-3761-a-player-file-names-the-dimensions-of-its-save.md)).

use crate::wire::{Nbt, NbtCompound};
use crate::world::WorldFolder;

/// The worlds of one save, each with vanilla's name of its dimension.
#[derive(Debug, Clone, Default)]
pub(crate) struct SaveWorlds(Vec<(String, String)>);

impl WorldFolder {
    /// This folder with its `worlds`, each as the dimension and the world ID. Player files then
    /// name the dimension, and what is read from them names the world.
    #[must_use]
    pub fn with_worlds(mut self, worlds: impl IntoIterator<Item = (String, String)>) -> Self {
        self.worlds = SaveWorlds(worlds.into_iter().collect());
        self
    }
}

impl SaveWorlds {
    /// Names worlds in `root`, a compound from a file.
    pub(super) fn to_worlds(&self, root: &mut NbtCompound) {
        rename(root, |name| {
            let found = self.0.iter().find(|(dimension, _)| dimension == name);
            found.map(|(_, world)| world.clone())
        });
    }

    /// Names dimensions in `root`, a compound for a file.
    pub(super) fn to_dimensions(&self, root: &mut NbtCompound) {
        rename(root, |name| {
            let found = self.0.iter().find(|(_, world)| world == name);
            found.map(|(dimension, _)| dimension.clone())
        });
    }
}

/// Changes the places that a player file names: where the player is, respawns and last died.
/// A name that `new` does not know stays.
fn rename(root: &mut NbtCompound, new: impl Fn(&str) -> Option<String>) {
    let renamed = |at: &NbtCompound, key| new(at.get(key)?.as_str()?);
    if let Some(name) = renamed(root, "Dimension") {
        root.insert("Dimension", Nbt::String(name));
    }
    for key in [super::respawn::KEY, super::last_death::KEY] {
        let Some(mut place) = root.get(key).and_then(Nbt::as_compound).cloned() else {
            continue;
        };
        if let Some(name) = renamed(&place, "dimension") {
            place.insert("dimension", Nbt::String(name));
            root.insert(key, Nbt::Compound(place));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(at: &str) -> NbtCompound {
        let place = || {
            let name = Nbt::String(at.to_owned());
            Nbt::Compound(NbtCompound::new().with("dimension", name))
        };
        NbtCompound::new()
            .with("Dimension", Nbt::String(at.to_owned()))
            .with("respawn", place())
            .with("LastDeathLocation", place())
    }

    #[test]
    fn worlds_of_the_save_are_dimensions_on_disk_and_others_keep_their_id() {
        let save = [("minecraft:overworld", "orewyn:world")];
        let worlds = SaveWorlds(save.map(|(d, w)| (d.to_owned(), w.to_owned())).into());
        let on_disk = |name| {
            let mut root = names(name);
            worlds.to_dimensions(&mut root);
            root
        };
        let in_memory = |name| {
            let mut root = names(name);
            worlds.to_worlds(&mut root);
            root
        };
        assert_eq!(on_disk("orewyn:world"), names("minecraft:overworld"));
        assert_eq!(in_memory("minecraft:overworld"), names("orewyn:world"));
        // What an older Orewyn saved, and a world with a folder of its own.
        assert_eq!(in_memory("orewyn:world"), names("orewyn:world"));
        assert_eq!(on_disk("orewyn:arena"), names("orewyn:arena"));
        // A dimension that no world of the save opens.
        assert_eq!(in_memory("minecraft:the_end"), names("minecraft:the_end"));
    }
}
