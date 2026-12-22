//! The point of interest types of vanilla 26.4.1 (`PoiTypes.bootstrap`).

/// What vanilla defines for one point of interest type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoiType {
    /// The ID without its namespace.
    pub name: &'static str,
    /// How many claims one point takes.
    pub max_tickets: i32,
    /// How close in blocks a claimer must be to use it.
    pub valid_range: i32,
}

const fn new(name: &'static str, max_tickets: i32, valid_range: i32) -> PoiType {
    PoiType {
        name,
        max_tickets,
        valid_range,
    }
}

/// Every type of the registry `minecraft:point_of_interest_type`, sorted by name.
pub const POI_TYPES: [PoiType; 21] = [
    new("armorer", 1, 1),
    new("bee_nest", 0, 1),
    new("beehive", 0, 1),
    new("butcher", 1, 1),
    new("cartographer", 1, 1),
    new("cleric", 1, 1),
    new("farmer", 1, 1),
    new("fisherman", 1, 1),
    new("fletcher", 1, 1),
    new("home", 1, 1),
    new("leatherworker", 1, 1),
    new("librarian", 1, 1),
    new("lightning_rod", 0, 1),
    new("lodestone", 0, 1),
    new("mason", 1, 1),
    new("meeting", 32, 6),
    new("nether_portal", 0, 1),
    new("shepherd", 1, 1),
    new("test_instance", 0, 1),
    new("toolsmith", 1, 1),
    new("weaponsmith", 1, 1),
];

/// The type with this ID, such as `minecraft:home`.
#[must_use]
pub fn poi_type(id: &str) -> Option<&'static PoiType> {
    let name = id.strip_prefix("minecraft:").unwrap_or(id);
    let at = POI_TYPES.binary_search_by_key(&name, |t| t.name).ok()?;
    POI_TYPES.get(at)
}
