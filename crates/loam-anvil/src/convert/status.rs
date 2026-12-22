//! The `status` of chunk NBT. Loam's statuses are finer than those of vanilla 26.4.1, which
//! makes noise, surface and carvers in one step, `terrain` (ADR 0190).

use loam_world::Status;

/// The vanilla status that a chunk at `status` is saved as: the last one that it has fully done.
pub fn vanilla_name(status: Status) -> &'static str {
    match status {
        Status::Empty => "empty",
        Status::Biomes | Status::Noise | Status::Surface => "biomes",
        Status::Carvers => "terrain",
        Status::Features => "features",
        Status::Light => "light",
        Status::Full => "full",
    }
}

/// The status of a chunk that vanilla, or an earlier Loam, saved under `name`.
pub fn from_vanilla_name(name: &str) -> Option<Status> {
    let short = name.strip_prefix("minecraft:").unwrap_or(name);
    match short {
        // Chunks that only have structure data, or the biomes for it, have no terrain yet.
        "structure_starts" | "structure_references" | "noise_biomes" => Some(Status::Empty),
        "terrain" => Some(Status::Carvers),
        "initialize_light" => Some(Status::Features),
        "spawn" => Some(Status::Light),
        // `noise`, `surface` and `carvers` are what Loam saved before 26.4.1's names.
        other => Status::from_name(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The statuses of `ChunkStatus` in 26.4.1; vanilla logs an error for any other name.
    const VANILLA: [&str; 11] = [
        "empty",
        "structure_starts",
        "structure_references",
        "noise_biomes",
        "biomes",
        "terrain",
        "features",
        "initialize_light",
        "light",
        "spawn",
        "full",
    ];

    #[test]
    fn every_saved_status_is_one_that_vanilla_knows() {
        for status in Status::ALL {
            let name = vanilla_name(status);
            assert!(VANILLA.contains(&name), "{status:?} is saved as {name}");
        }
    }

    #[test]
    fn every_vanilla_status_loads() {
        for name in VANILLA {
            let name = format!("minecraft:{name}");
            assert!(from_vanilla_name(&name).is_some(), "{name}");
        }
        assert_eq!(
            from_vanilla_name("minecraft:terrain"),
            Some(Status::Carvers)
        );
        assert_eq!(
            from_vanilla_name("minecraft:carvers"),
            Some(Status::Carvers)
        );
        assert_eq!(from_vanilla_name("minecraft:full"), Some(Status::Full));
        assert_eq!(from_vanilla_name("minecraft:nope"), None);
    }
}
