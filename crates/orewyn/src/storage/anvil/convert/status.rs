//! Chunk statuses by the names that vanilla saves. Vanilla 26.4.1 has one `terrain` status
//! for what the model splits into `noise`, `surface` and `carvers`, and refuses other names.

use orewyn_shared::world::Status;

/// The name that is written. A terrain that is not complete is saved as `biomes`, so that
/// vanilla makes it again.
pub(super) fn name(status: Status) -> &'static str {
    match status {
        Status::Noise | Status::Surface => "biomes",
        Status::Carvers => "terrain",
        other => other.name(),
    }
}

/// The status of a saved name, for the vanilla names and the model's own.
pub(super) fn from_name(name: &str) -> Option<Status> {
    match name.strip_prefix("minecraft:").unwrap_or(name) {
        // These chunks have no blocks yet.
        "structure_starts" | "structure_references" | "noise_biomes" => Some(Status::Empty),
        "terrain" => Some(Status::Carvers),
        "initialize_light" => Some(Status::Features),
        "spawn" => Some(Status::Light),
        other => Status::from_name(other),
    }
}
