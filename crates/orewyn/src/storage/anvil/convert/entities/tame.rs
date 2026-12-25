//! The `Owner` and `Sitting` keys of a tamed animal.

use orewyn_shared::world::mobs::Tame;

use crate::wire::{Nbt, NbtCompound};

const OWNER: &str = "Owner";
const SITTING: &str = "Sitting";

/// The owner of a tamed animal. Items and projectiles have an `Owner` too, but no
/// `Sitting`, which vanilla writes for every animal that can be tamed.
pub(super) fn read(nbt: &NbtCompound) -> Option<Tame> {
    let (Some(Nbt::IntArray(parts)), Some(Nbt::Byte(sitting))) = (nbt.get(OWNER), nbt.get(SITTING))
    else {
        return None;
    };
    if parts.len() != 4 {
        return None;
    }
    let mut owner = [0; 16];
    for (out, part) in owner.as_chunks_mut::<4>().0.iter_mut().zip(parts) {
        *out = part.to_be_bytes();
    }
    Some(Tame {
        owner,
        sitting: *sitting != 0,
    })
}

pub(super) fn write(out: &mut NbtCompound, tame: Tame) {
    let (chunks, _) = tame.owner.as_chunks::<4>();
    let parts = chunks.iter().map(|c| i32::from_be_bytes(*c)).collect();
    out.insert(OWNER, Nbt::IntArray(parts));
    out.insert(SITTING, Nbt::Byte(tame.sitting.into()));
}

#[cfg(test)]
mod tests {
    use orewyn_shared::world::mobs::Tame;

    use super::super::compound;
    use crate::wire::{Nbt, NbtCompound, NbtList, encode_to_vec};

    #[test]
    fn a_loaded_wolf_that_was_told_to_stand_is_written_standing() {
        let wolf = NbtCompound::new()
            .with("id", Nbt::String("minecraft:wolf".into()))
            .with("UUID", Nbt::IntArray(vec![1, 2, 3, 4]))
            .with(
                "Pos",
                Nbt::List(
                    NbtList::new([0.5, 63.0, 0.5].map(Nbt::Double).to_vec()).unwrap_or_default(),
                ),
            )
            .with("Owner", Nbt::IntArray(vec![5, 6, 7, 8]))
            .with("Sitting", Nbt::Byte(1));
        let mut saved = compound::read(&wolf).unwrap_or_else(|| panic!("a wolf"));
        assert_eq!(saved.nbt, encode_to_vec(&wolf));
        let tame = saved.tame.unwrap_or_else(|| panic!("tamed"));
        assert!(tame.sitting);
        saved.tame = Some(Tame {
            sitting: false,
            ..tame
        });
        let out = compound::write(&saved, "test").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(out.get("Sitting"), Some(&Nbt::Byte(0)));
        assert_eq!(out.get("Owner"), wolf.get("Owner"));
    }
}
