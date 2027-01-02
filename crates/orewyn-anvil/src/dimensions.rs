//! The names of worlds in the files of a save: on disk a world of the save has vanilla's
//! dimension name, in memory its world ID
//! ([ADR-3761](../../../docs/adr/ADR-3761-a-player-file-names-the-dimensions-of-its-save.md),
//! [ADR-3852](../../../docs/adr/ADR-3852-maps-and-compasses-name-the-dimensions-of-their-save.md)).

use crate::players::{last_death, respawn};
use crate::wire::{Nbt, NbtCompound};
use crate::world::WorldFolder;

/// The component of a lodestone compass, whose target names a dimension.
const TRACKER: &str = "minecraft:lodestone_tracker";

/// The worlds of one save, each with vanilla's name of its dimension.
#[derive(Debug, Clone, Default)]
pub(crate) struct SaveWorlds(Vec<(String, String)>);

impl WorldFolder {
    /// This folder with its `worlds`, each as the dimension and the world ID. Player files and
    /// maps then name the dimension, and what is read from them names the world.
    #[must_use]
    pub fn with_worlds(mut self, worlds: impl IntoIterator<Item = (String, String)>) -> Self {
        self.worlds = worlds.into_iter().collect();
        self
    }
}

impl FromIterator<(String, String)> for SaveWorlds {
    fn from_iter<T: IntoIterator<Item = (String, String)>>(worlds: T) -> Self {
        Self(worlds.into_iter().collect())
    }
}

impl SaveWorlds {
    /// The world ID of the dimension `name`; a name that no world of the save has stays.
    pub(crate) fn world(&self, name: &str) -> String {
        let found = self.0.iter().find(|(dimension, _)| dimension == name);
        found.map_or(name, |(_, world)| world).to_owned()
    }

    /// The dimension of the world `name`; a world that is not of the save stays.
    pub(crate) fn dimension(&self, name: &str) -> String {
        let found = self.0.iter().find(|(_, world)| world == name);
        found.map_or(name, |(dimension, _)| dimension).to_owned()
    }

    /// Names worlds in `root`, a compound from a file.
    pub(crate) fn to_worlds(&self, root: &mut NbtCompound) {
        places(root, &|name| self.world(name));
        trackers(root, &|name| self.world(name));
    }

    /// Names dimensions in `root`, a compound for a file.
    pub(crate) fn to_dimensions(&self, root: &mut NbtCompound) {
        places(root, &|name| self.dimension(name));
        trackers(root, &|name| self.dimension(name));
    }

    /// Names dimensions in the compasses of `value`, such as a list of block entities.
    pub(crate) fn compasses_to_dimensions(&self, value: &mut Nbt) {
        inside(value, &|name| self.dimension(name));
    }
}

fn rename(at: &mut NbtCompound, key: &str, new: &impl Fn(&str) -> String) {
    if let Some(Nbt::String(name)) = at.get_mut(key) {
        *name = new(name);
    }
}

/// Changes the places that a player file names: where the player is, respawns and last died.
fn places(root: &mut NbtCompound, new: &impl Fn(&str) -> String) {
    rename(root, "Dimension", new);
    for key in [respawn::KEY, last_death::KEY] {
        if let Some(Nbt::Compound(place)) = root.get_mut(key) {
            rename(place, "dimension", new);
        }
    }
}

/// Changes the lodestone of every compass in `at`, however deep it is carried.
fn trackers(at: &mut NbtCompound, new: &impl Fn(&str) -> String) {
    if let Some(Nbt::Compound(tracker)) = at.get_mut(TRACKER)
        && let Some(Nbt::Compound(target)) = tracker.get_mut("target")
    {
        rename(target, "dimension", new);
    }
    at.values_mut().for_each(|value| inside(value, new));
}

fn inside(value: &mut Nbt, new: &impl Fn(&str) -> String) {
    match value {
        Nbt::Compound(compound) => trackers(compound, new),
        Nbt::List(list) => list.compounds_mut().for_each(|c| trackers(c, new)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string(name: &str) -> Nbt {
        Nbt::String(name.to_owned())
    }

    /// A player file with a compass in a box.
    fn names(at: &str) -> NbtCompound {
        let place = || Nbt::Compound(NbtCompound::new().with("dimension", string(at)));
        let tracker = NbtCompound::new().with("target", place());
        let components = NbtCompound::new().with(TRACKER, Nbt::Compound(tracker));
        let compass = NbtCompound::new().with("components", Nbt::Compound(components));
        let boxed = orewyn_model::wire::NbtList::new(vec![Nbt::Compound(compass)]);
        NbtCompound::new()
            .with("Dimension", string(at))
            .with("respawn", place())
            .with("LastDeathLocation", place())
            .with("Inventory", Nbt::List(boxed.unwrap()))
    }

    #[test]
    fn worlds_of_the_save_are_dimensions_on_disk_and_others_keep_their_id() {
        let save = [("minecraft:overworld", "orewyn:world")];
        let worlds: SaveWorlds = save
            .map(|(d, w)| (d.to_owned(), w.to_owned()))
            .into_iter()
            .collect();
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
