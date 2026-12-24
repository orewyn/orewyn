//! The blocks that hold items, and how their block entities are read and written.

use std::sync::Arc;

use crate::model::item::{CAMPFIRE_SLOTS, ContainerData, CookingKind, ItemStack};
use orewyn_shared::world::BlockRegistry;
use orewyn_shared::world::behaviour::{BlockView, Pos, Side};

use crate::kernel::blocks::write::Editor;
use crate::kernel::tick::State;

/// What a block with a screen is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A chest, barrel or shulker box: rows of 9. The text is its block entity type.
    Rows(&'static str),
    /// A shulker box.
    Shulker,
    Ender,
    Hopper,
    /// A dispenser or dropper.
    Grid(&'static str),
    Crafter,
    Furnace(CookingKind),
    Brewing,
    Crafting,
    Stonecutter,
    Cartography,
    Enchanting,
    Smithing,
    /// A beacon: a payment slot that is the player's, and powers in the block entity.
    Beacon,
    /// A campfire or soul campfire, which has places but no screen.
    Campfire,
}

impl Kind {
    /// The kind of a block, by its name.
    pub(crate) fn of(block: &str) -> Option<Self> {
        let name = block.strip_prefix("minecraft:")?;
        Some(match name {
            "ender_chest" => Self::Ender,
            "trapped_chest" => Self::Rows("minecraft:trapped_chest"),
            "barrel" => Self::Rows("minecraft:barrel"),
            "hopper" => Self::Hopper,
            "dispenser" => Self::Grid("minecraft:dispenser"),
            "dropper" => Self::Grid("minecraft:dropper"),
            "crafter" => Self::Crafter,
            "furnace" => Self::Furnace(CookingKind::Smelting),
            "blast_furnace" => Self::Furnace(CookingKind::Blasting),
            "smoker" => Self::Furnace(CookingKind::Smoking),
            "brewing_stand" => Self::Brewing,
            "crafting_table" => Self::Crafting,
            "stonecutter" => Self::Stonecutter,
            "cartography_table" => Self::Cartography,
            "enchanting_table" => Self::Enchanting,
            "smithing_table" => Self::Smithing,
            "beacon" => Self::Beacon,
            "campfire" | "soul_campfire" => Self::Campfire,
            _ if name.ends_with("shulker_box") => Self::Shulker,
            _ if name == "chest" || name.ends_with("_chest") => Self::Rows("minecraft:chest"),
            _ => return None,
        })
    }

    /// Whether a player can open it. A campfire has places but no screen.
    pub(crate) const fn has_screen(self) -> bool {
        !matches!(self, Self::Campfire | Self::Furnace(CookingKind::Campfire))
    }

    /// The slots of one block of the kind, and its block entity type.
    pub(crate) const fn entity(self) -> Option<(&'static str, u8)> {
        match self {
            Self::Rows(id) => Some((id, 27)),
            Self::Shulker => Some(("minecraft:shulker_box", 27)),
            Self::Hopper => Some(("minecraft:hopper", 5)),
            Self::Grid(id) => Some((id, 9)),
            Self::Crafter => Some(("minecraft:crafter", 9)),
            Self::Furnace(CookingKind::Smelting) => Some(("minecraft:furnace", 3)),
            Self::Furnace(CookingKind::Blasting) => Some(("minecraft:blast_furnace", 3)),
            Self::Furnace(CookingKind::Smoking) => Some(("minecraft:smoker", 3)),
            Self::Brewing => Some(("minecraft:brewing_stand", 5)),
            Self::Beacon => Some(("minecraft:beacon", 0)),
            Self::Campfire | Self::Furnace(CookingKind::Campfire) =>
            {
                #[allow(clippy::cast_possible_truncation, reason = "four slots")]
                Some(("minecraft:campfire", CAMPFIRE_SLOTS as u8))
            }
            Self::Ender
            | Self::Crafting
            | Self::Stonecutter
            | Self::Cartography
            | Self::Enchanting
            | Self::Smithing => None,
        }
    }
}

/// The other half of a double chest, and whether `pos` is the first half.
fn partner(pos: Pos, properties: &[(Arc<str>, Arc<str>)]) -> Option<(Pos, bool)> {
    let get = |name: &str| properties.iter().find(|p| &*p.0 == name).map(|p| &*p.1);
    let right = match get("type")? {
        "right" => true,
        "left" => false,
        _ => return None,
    };
    let (clockwise, counter) = match get("facing")? {
        "north" => (Side::East, Side::West),
        "south" => (Side::West, Side::East),
        "west" => (Side::North, Side::South),
        "east" => (Side::South, Side::North),
        _ => return None,
    };
    let side = if right { counter } else { clockwise };
    Some((side.from(pos), right))
}

/// The kind of the block at `pos`, with the positions that its screen shows: both halves
/// of a double chest, the first half first. `state_at` reads the block state of a position.
pub(crate) fn resolve(
    registry: &BlockRegistry,
    state_at: impl Fn(Pos) -> Option<u32>,
    pos: Pos,
) -> Option<(Kind, Vec<Pos>)> {
    let state = state_at(pos)?;
    let name = registry.block_name(state)?;
    let kind = Kind::of(name)?;
    let properties = &registry.state(state)?.properties;
    let other = partner(pos, properties)
        .filter(|(at, _)| state_at(*at).is_some_and(|s| registry.block_name(s) == Some(name)));
    let at = match other {
        Some((other, true)) => vec![pos, other],
        Some((other, false)) => vec![other, pos],
        None => vec![pos],
    };
    Some((kind, at))
}

impl Editor<'_> {
    /// Tells the comparators that read the container at `pos` that its contents changed.
    pub(crate) fn tell_comparators(&mut self, pos: Pos) {
        // The comparators of both halves of a large chest hear of a change in either.
        let chunks = &*self.chunks;
        let halves = chunks
            .registry()
            .and_then(|r| resolve(r, |at| chunks.state(at), pos))
            .map_or_else(|| vec![pos], |(_, at)| at);
        for pos in halves {
            if let Some(state) = self.chunks.state(pos) {
                self.live_any(state, |live, level| live.output_changed(level, pos));
            }
        }
    }
}

impl State {
    /// The kind of the block at `pos`, with the positions that its screen shows.
    pub(crate) fn container_at(&self, world: &str, pos: Pos) -> Option<(Kind, Vec<Pos>)> {
        let chunks = self.chunks.get(world)?;
        resolve(chunks.registry()?, |at| chunks.state(at), pos)
    }

    /// What the block entity at `pos` holds; empty for a block that never held anything.
    pub(crate) fn read_container(&self, world: &str, pos: Pos) -> ContainerData {
        let data = &self.inventories.data;
        let nbt = self.chunks.get(world).and_then(|c| c.block_entity(pos));
        if nbt.is_some() {
            if let Some(active) = self.inventories.furnaces.get(world, pos) {
                return active.data();
            }
            if let Some(active) = self.inventories.stands.get(world, pos) {
                return active.data();
            }
            if let Some(active) = self.inventories.campfires.get(&(world.to_owned(), pos)) {
                return active.clone();
            }
        }
        match (&data.format, nbt) {
            (Some(format), Some(nbt)) => format.read(&data.table, nbt),
            _ => ContainerData::default(),
        }
    }

    /// Writes the contents into the block entity, so the next save of the chunk keeps them.
    pub(crate) fn write_container(
        &mut self,
        world: &str,
        pos: Pos,
        kind: Kind,
        data: &ContainerData,
    ) {
        let Some((entity, _)) = kind.entity() else {
            return;
        };
        let Some(format) = self.inventories.data.format.clone() else {
            return;
        };
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let old = chunks.block_entity(pos).unwrap_or_default().to_vec();
        chunks.set_block_entity(pos, format.write(&old, entity, data));
        let chunk = orewyn_shared::world::ChunkPos::of_block(pos[0], pos[2]);
        self.blocks.stored.insert((world.to_owned(), chunk));
        self.tell_comparators(world, pos);
    }

    /// Keeps the new contents of a block, and takes up the work that they give it.
    pub(crate) fn put_contents(&mut self, world: &str, pos: Pos, kind: Kind, data: &ContainerData) {
        match kind {
            Kind::Furnace(_) => self.wake_furnace(world, pos, data),
            Kind::Brewing => self.wake_stand(world, pos, data),
            _ => self.write_container(world, pos, kind, data),
        }
    }

    /// Tells the comparators that read the container at `pos` that its contents changed.
    pub(crate) fn tell_comparators(&mut self, world: &str, pos: Pos) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        chunks.live.items = Some(Arc::clone(&self.inventories.data));
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        Editor::new(chunks, changed).tell_comparators(pos);
    }

    /// The slots of one block of a container.
    pub(crate) fn container_slots(
        &self,
        world: &str,
        pos: Pos,
        size: u8,
    ) -> Vec<Option<ItemStack>> {
        let mut slots = vec![None; usize::from(size)];
        for (at, stack) in self.read_container(world, pos).items {
            if let Some(slot) = slots.get_mut(usize::from(at)) {
                *slot = Some(stack);
            }
        }
        slots
    }
}
