//! The point of interest types of vanilla 26.4.1 (`PoiTypes.bootstrap`) and their tags.

use crate::world::chunk::Chunk;
use crate::world::pos::BlockPos;
use crate::world::prelude::*;
use crate::world::registry::BlockRegistry;

/// A point of interest in a world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    /// The block.
    pub pos: [i32; 3],
    /// What it is.
    pub kind: &'static PoiType,
    /// The claims that are still free.
    pub free_tickets: i32,
}

/// Which points a query wants, by their tickets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Occupancy {
    /// At least one ticket is free.
    HasSpace,
    /// At least one ticket is taken.
    IsOccupied,
    /// Every point.
    Any,
}

impl Occupancy {
    /// Whether `point` is one of these.
    #[must_use]
    pub const fn accepts(self, point: &Point) -> bool {
        match self {
            Self::HasSpace => point.free_tickets > 0,
            Self::IsOccupied => point.free_tickets != point.kind.max_tickets,
            Self::Any => true,
        }
    }
}

/// What vanilla defines for one point of interest type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoiType {
    /// The ID without its namespace.
    pub name: &'static str,
    /// The ID.
    pub id: &'static str,
    /// How many claims one point takes.
    pub max_tickets: i32,
    /// How close in blocks a claimer must be to use it.
    pub valid_range: i32,
    /// The blocks that are such a point, without their namespace. Of a bed, only the head.
    pub blocks: &'static [&'static str],
}

macro_rules! new {
    ($name:literal, $tickets:literal, $range:literal, $blocks:expr) => {
        PoiType {
            name: $name,
            id: concat!("minecraft:", $name),
            max_tickets: $tickets,
            valid_range: $range,
            blocks: $blocks,
        }
    };
}

/// The blocks of the beds, without their namespace.
pub const BEDS: &[&str] = &[
    "black_bed",
    "blue_bed",
    "brown_bed",
    "cyan_bed",
    "gray_bed",
    "green_bed",
    "light_blue_bed",
    "light_gray_bed",
    "lime_bed",
    "magenta_bed",
    "orange_bed",
    "pink_bed",
    "purple_bed",
    "red_bed",
    "white_bed",
    "yellow_bed",
];

/// Every type of the registry `minecraft:point_of_interest_type`, sorted by name.
pub const POI_TYPES: [PoiType; 21] = [
    new!("armorer", 1, 1, &["blast_furnace"]),
    new!("bee_nest", 0, 1, &["bee_nest"]),
    new!("beehive", 0, 1, &["beehive"]),
    new!("butcher", 1, 1, &["smoker"]),
    new!("cartographer", 1, 1, &["cartography_table"]),
    new!("cleric", 1, 1, &["brewing_stand"]),
    new!("farmer", 1, 1, &["composter"]),
    new!("fisherman", 1, 1, &["barrel"]),
    new!("fletcher", 1, 1, &["fletching_table"]),
    new!("home", 1, 1, BEDS),
    new!(
        "leatherworker",
        1,
        1,
        &[
            "cauldron",
            "lava_cauldron",
            "powder_snow_cauldron",
            "water_cauldron"
        ]
    ),
    new!("librarian", 1, 1, &["lectern"]),
    new!(
        "lightning_rod",
        0,
        1,
        &[
            "exposed_lightning_rod",
            "lightning_rod",
            "oxidized_lightning_rod",
            "waxed_exposed_lightning_rod",
            "waxed_lightning_rod",
            "waxed_oxidized_lightning_rod",
            "waxed_weathered_lightning_rod",
            "weathered_lightning_rod"
        ]
    ),
    new!("lodestone", 0, 1, &["lodestone"]),
    new!("mason", 1, 1, &["stonecutter"]),
    new!("meeting", 32, 6, &["bell"]),
    new!("nether_portal", 0, 1, &["nether_portal"]),
    new!("shepherd", 1, 1, &["loom"]),
    new!("test_instance", 0, 1, &["test_instance_block"]),
    new!("toolsmith", 1, 1, &["smithing_table"]),
    new!("weaponsmith", 1, 1, &["grindstone"]),
];

/// The tags of the registry, with their types.
const TAGS: [(&str, &[&str]); 3] = [
    (
        "acquirable_job_site",
        &[
            "armorer",
            "butcher",
            "cartographer",
            "cleric",
            "farmer",
            "fisherman",
            "fletcher",
            "leatherworker",
            "librarian",
            "mason",
            "shepherd",
            "toolsmith",
            "weaponsmith",
        ],
    ),
    ("bee_home", &["beehive", "bee_nest"]),
    (
        "village",
        &[
            "armorer",
            "butcher",
            "cartographer",
            "cleric",
            "farmer",
            "fisherman",
            "fletcher",
            "leatherworker",
            "librarian",
            "mason",
            "shepherd",
            "toolsmith",
            "weaponsmith",
            "home",
            "meeting",
        ],
    ),
];

/// The type with this ID, such as `minecraft:home`.
#[must_use]
pub fn poi_type(id: &str) -> Option<&'static PoiType> {
    let name = id.strip_prefix("minecraft:").unwrap_or(id);
    let at = POI_TYPES.binary_search_by_key(&name, |t| t.name).ok()?;
    POI_TYPES.get(at)
}

/// The types that a type ID or a tag written with `#` names, or `None` if it names nothing.
#[must_use]
pub fn poi_types(name: &str) -> Option<Vec<&'static PoiType>> {
    let Some(tag) = name.strip_prefix('#') else {
        return poi_type(name).map(|t| vec![t]);
    };
    let tag = tag.strip_prefix("minecraft:").unwrap_or(tag);
    let (_, members) = TAGS.iter().find(|(known, _)| *known == tag)?;
    Some(members.iter().filter_map(|m| poi_type(m)).collect())
}

/// The type of point that a block state is.
#[must_use]
pub fn poi_of_state(registry: &BlockRegistry, state: u32) -> Option<&'static PoiType> {
    let name = registry.block_name(state)?.strip_prefix("minecraft:")?;
    let kind = POI_TYPES.iter().find(|t| t.blocks.contains(&name))?;
    let foot = || {
        let info = registry.state(state);
        info.is_some_and(|i| i.pairs().any(|pair| pair == ("part", "foot")))
    };
    (kind.name != "home" || !foot()).then_some(kind)
}

/// The points that the blocks of a chunk are, of the types that `wanted` accepts, lowest first.
#[must_use]
pub fn points_in(
    chunk: &Chunk,
    registry: &BlockRegistry,
    wanted: impl Fn(&PoiType) -> bool,
) -> Vec<Point> {
    let kind = |state| poi_of_state(registry, state).filter(|k| wanted(k));
    let found = chunk.find_blocks(|state| kind(state).is_some());
    let point = |pos @ [x, y, z]: [i32; 3]| {
        let kind = kind(chunk.block(x, y, z)?)?;
        let taken = chunk.claims.get(&BlockPos { x, y, z }).copied();
        let free_tickets = (kind.max_tickets - taken.unwrap_or(0)).clamp(0, kind.max_tickets);
        Some(Point {
            pos,
            kind,
            free_tickets,
        })
    };
    found.into_iter().filter_map(point).collect()
}
