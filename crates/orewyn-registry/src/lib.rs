//! The entries that data packs and plugins add to the registries that clients get
//! ([ADR-2615](../../../docs/adr/ADR-2615-plugins-add-registry-entries-as-data.md)). Each is
//! checked as strictly as the client reads it, because a client that cannot read one
//! disconnects.

mod dialog;
mod form;
mod forms;
mod load;
mod path;

pub use dialog::{ItemCheck, check_dialog};
pub use load::{Added, Candidate, Refused, load};
pub use path::{File, parse_path};

/// The registries that can be added to, by the folder of their files.
pub const REGISTRIES: [&str; 9] = [
    "banner_pattern",
    "damage_type",
    "enchantment",
    "instrument",
    "jukebox_song",
    "painting_variant",
    "trim_material",
    "trim_pattern",
    "worldgen/biome",
];

/// The most entries of all registries together.
pub const MAX_ENTRIES: usize = 1024;
/// The most bytes of the entries of one registry, as they are sent.
pub const MAX_REGISTRY_BYTES: usize = 1 << 20;

/// What an entry may name. A registry is named by the folder of its tags, such as `item` or
/// `worldgen/biome`, and an entry by its full ID.
pub trait Known {
    /// Whether the registry has the entry, not counting the ones that are added now.
    fn entry(&self, registry: &str, id: &str) -> bool;
    /// Whether clients are told a tag of the registry.
    fn tag(&self, registry: &str, tag: &str) -> bool;
    /// Whether the block has the property with this value.
    fn property(&self, block: &str, name: &str, value: &str) -> bool;
}

/// Whether `id` is a namespace and a path as vanilla allows them.
#[must_use]
pub fn valid_id(id: &str) -> bool {
    let plain = |c: char| matches!(c, 'a'..='z' | '0'..='9' | '_' | '-' | '.');
    let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
    !namespace.is_empty()
        && !path.is_empty()
        && id.len() <= 256
        && namespace.chars().all(plain)
        && path.chars().all(|c| plain(c) || c == '/')
}

/// `id` with `minecraft:` where it has no namespace.
#[must_use]
pub fn full(id: &str) -> String {
    if id.contains(':') {
        id.to_owned()
    } else {
        format!("minecraft:{id}")
    }
}
