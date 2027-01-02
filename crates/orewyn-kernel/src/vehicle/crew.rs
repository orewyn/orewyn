//! The riders of a vehicle, as its chunk saves them
//! ([ADR-3719](../../../../docs/adr/ADR-3719-riders-are-saved-with-their-vehicle.md)).

use orewyn_shared::world::SavedEntity;

/// Who rides a boat or a minecart, for its chunk.
#[derive(Debug, Clone, Default)]
pub(crate) struct Crew {
    /// Loaded, and not yet in the world.
    pub boarding: Vec<SavedEntity>,
    /// Those that sit in it, as the last save found them.
    pub seated: Vec<SavedEntity>,
}

impl Crew {
    /// A crew as chunk data holds it.
    pub(crate) fn loaded(riders: &[SavedEntity]) -> Self {
        Self {
            boarding: riders.to_vec(),
            seated: Vec::new(),
        }
    }

    /// Every rider, as chunk data holds them.
    pub(crate) fn saved(&self) -> Vec<SavedEntity> {
        self.boarding.iter().chain(&self.seated).cloned().collect()
    }
}
