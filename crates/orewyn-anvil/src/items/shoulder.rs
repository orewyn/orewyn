//! What sits on a player's shoulder, as vanilla 26.4.1 writes it.

use orewyn_shared::world::SavedEntity;

use super::{VanillaContainers, decode, int};
use crate::convert::entities::compound;
use crate::model::item::ShoulderFormat;
use crate::wire::{Nbt, NbtList, encode_to_vec};

impl ShoulderFormat for VanillaContainers {
    fn stow_rider(&self, rider: &SavedEntity) -> Option<Vec<u8>> {
        let c = compound::write(rider, "an entity on a shoulder")
            .inspect_err(|e| tracing::error!(exception.message = %e, "a rider was not stored"))
            .ok()?;
        Some(encode_to_vec(&c))
    }

    fn unstow_rider(&self, rider: &[u8], position: [f64; 3]) -> Option<SavedEntity> {
        let mut c = decode(rider);
        let at = position.iter().map(|&v| Nbt::Double(v)).collect();
        c.insert("Pos", Nbt::List(NbtList::new(at).ok()?));
        c.remove("Motion");
        let mut saved = compound::read(&c)?;
        saved.position = position.into();
        saved.motion = [0.0; 3].into();
        Some(saved)
    }

    fn parrot_variant(&self, rider: &[u8]) -> Option<u32> {
        let c = decode(rider);
        let parrot = c.get("id").and_then(Nbt::as_str) == Some("minecraft:parrot");
        parrot.then(|| u32::try_from(int(c.get("Variant")).unwrap_or(0)).unwrap_or(0))
    }
}
