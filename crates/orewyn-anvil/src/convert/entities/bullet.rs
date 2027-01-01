//! The fields of vanilla's `ShulkerBullet`.

use crate::wire::{Nbt, NbtCompound};
use orewyn_shared::world::SavedBullet;

use super::compound::{uuid_ints, uuid_of};

const HEADING: [&str; 3] = ["TXD", "TYD", "TZD"];

pub(super) fn read(nbt: &NbtCompound) -> SavedBullet {
    let heading = HEADING.map(|key| match nbt.get(key) {
        Some(Nbt::Double(v)) if v.is_finite() => *v,
        _ => 0.0,
    });
    let side = match nbt.get("Dir") {
        Some(Nbt::Int(v)) => u8::try_from(*v).ok(),
        _ => None,
    };
    let steps = match nbt.get("Steps") {
        Some(Nbt::Int(v)) => u32::try_from(*v).unwrap_or_default(),
        _ => 0,
    };
    SavedBullet {
        target: uuid_of(nbt, "Target"),
        heading: heading.into(),
        side,
        steps,
    }
}

/// Writes over what an older save left in `out`.
pub(super) fn write(bullet: &SavedBullet, out: &mut NbtCompound) {
    out.remove("Target");
    if let Some(uuid) = bullet.target {
        out.insert("Target", uuid_ints(uuid));
    }
    out.remove("Dir");
    if let Some(side) = bullet.side {
        out.insert("Dir", Nbt::Int(side.into()));
    }
    let steps = i32::try_from(bullet.steps).unwrap_or(i32::MAX);
    out.insert("Steps", Nbt::Int(steps));
    for (key, value) in HEADING.into_iter().zip(<[f64; 3]>::from(bullet.heading)) {
        out.insert(key, Nbt::Double(value));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_way_is_read_as_it_was_written() {
        let bullet = SavedBullet {
            target: Some([7; 16]),
            heading: [0.15, 0.0, -0.1].into(),
            side: Some(5),
            steps: 30,
        };
        let mut out = NbtCompound::new();
        write(&bullet, &mut out);
        assert_eq!(read(&out), bullet);
        // One that lost its target keeps none of the old one.
        write(&SavedBullet::default(), &mut out);
        assert_eq!(read(&out), SavedBullet::default());
    }
}
