//! The looks that the provider of a world's mobs sets on one of them
//! ([ADR-0709](../../../../../docs/adr/ADR-0709-the-provider-of-mobs-sets-how-they-look.md)).

use orewyn_shared::world::tag::{Compound, Tag};

use super::{POSES, Packed, villager};
use crate::model::{Metadata, MetadataValue};

/// The index of the pose in the data of every entity.
const POSE: u8 = 6;
/// The keys that change the body, which is the instance's.
const BODY: [&str; 2] = ["baby", "size"];

/// What changes on a mob of the type `kind` that shows `current` when it is given `looks`.
///
/// # Errors
///
/// The first key that the type does not have, or whose value it does not take. Nothing
/// changes then.
pub fn mob_looks(
    kind: &str,
    current: &[Metadata],
    looks: &Compound,
) -> Result<Vec<Metadata>, String> {
    let mut rest = looks.clone();
    let of_villager = villager(kind, &mut rest).map_err(str::to_owned)?;
    let mut packed = Packed::default();
    for (key, tag) in &rest {
        let taken = match (key.as_str(), tag) {
            ("pose", Tag::String(name)) => {
                let pose = POSES.iter().find(|(n, _)| n == name);
                pose.map(|&(_, pose)| packed.value(POSE, MetadataValue::Pose(pose)))
                    .is_some()
            }
            (key, _) if BODY.contains(&key) => false,
            (key, tag) => packed.key(kind, key, tag) == Some(true),
        };
        if !taken {
            return Err(key.clone());
        }
    }
    let mut changed = packed.finish_over(current);
    changed.extend(of_villager);
    changed.retain(|entry| !current.contains(entry));
    Ok(changed)
}

#[cfg(test)]
mod tests;
