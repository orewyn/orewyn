//! Which block states count as the ground of old terrain, and which as its surface.

use std::path::Path;

use crate::vanilla::worldgen::features::{Tags, flag, library_of};

/// `BlendingData.SURFACE_BLOCKS`.
const SURFACE: [&str; 11] = [
    "minecraft:podzol",
    "minecraft:gravel",
    "minecraft:grass_block",
    "minecraft:stone",
    "minecraft:coarse_dirt",
    "minecraft:sand",
    "minecraft:red_sand",
    "minecraft:mycelium",
    "minecraft:snow_block",
    "minecraft:terracotta",
    "minecraft:dirt",
];

/// One flag of each kind for every block state ID.
pub(super) struct Ground {
    ground: Vec<bool>,
    surface: Vec<bool>,
}

impl Ground {
    pub(super) fn load(vanilla_dir: &Path) -> Result<Self, String> {
        let library = library_of(vanilla_dir).map_err(|e| e.to_string())?;
        let registry = &library.shared.registry;
        let tags = Tags::load(vanilla_dir, "block");
        let (mut ground, mut surface) = (Vec::new(), Vec::new());
        for state in 0..u32::try_from(registry.len()).unwrap_or(0) {
            let name = registry.name(state);
            let passed_over = tags.contains("leaves", name)
                || tags.contains("logs", name)
                || name == "minecraft:brown_mushroom_block"
                || name == "minecraft:red_mushroom_block";
            let empty = registry.has(state, flag::AIR) || registry.has(state, flag::NO_COLLISION);
            ground.push(!empty && !passed_over);
            surface.push(SURFACE.contains(&name));
        }
        Ok(Self { ground, surface })
    }

    /// `isGround`: solid, and no part of a tree or a huge mushroom.
    pub(super) fn is_ground(&self, state: u32) -> bool {
        set(&self.ground, state)
    }

    pub(super) fn is_surface(&self, state: u32) -> bool {
        set(&self.surface, state)
    }
}

fn set(flags: &[bool], state: u32) -> bool {
    usize::try_from(state)
        .ok()
        .and_then(|i| flags.get(i))
        .is_some_and(|flag| *flag)
}
