//! The bounds of the spawn lists that a plugin says.

use orewyn_shared::world::mobs::SpawnList;
use orewyn_shared::world::spawning::{MAX_GROUP, MAX_WEIGHT};

/// The most lists of one provider, and the most mobs of them all.
const MAX_LISTS: usize = 1_024;
const MAX_LISTED: usize = 16_384;

/// The lists, when the spawn cycle can take them.
pub(super) fn checked(lists: Vec<SpawnList>) -> Result<Vec<SpawnList>, String> {
    let mobs = || lists.iter().flat_map(|l| &l.mobs);
    if lists.len() > MAX_LISTS || mobs().count() > MAX_LISTED {
        return Err(format!(
            "they are more than {MAX_LISTS} lists or {MAX_LISTED} mobs"
        ));
    }
    let fits = mobs().all(|mob| {
        let (least, most) = mob.group;
        (1..=MAX_WEIGHT).contains(&mob.weight) && 1 <= least && least <= most && most <= MAX_GROUP
    });
    if !fits {
        return Err(format!(
            "a weight is 1 to {MAX_WEIGHT}, and a group `[least, most]`, each 1 to {MAX_GROUP}"
        ));
    }
    Ok(lists)
}

#[cfg(test)]
mod tests {
    use orewyn_shared::world::mobs::{ListedMob, SpawnPlace};
    use orewyn_shared::world::spawning::Category;

    use super::*;

    fn of(weight: u32, group: (u32, u32)) -> Vec<SpawnList> {
        let mob = ListedMob {
            kind: "cow".to_owned(),
            weight,
            group,
        };
        vec![SpawnList {
            place: SpawnPlace::Biome("minecraft:plains".to_owned()),
            category: Category::Creature,
            mobs: vec![mob],
        }]
    }

    #[test]
    fn spawn_lists_outside_the_bounds_are_refused() {
        assert!(checked(of(1, (1, MAX_GROUP))).is_ok());
        for lists in [
            of(0, (1, 1)),
            of(MAX_WEIGHT + 1, (1, 1)),
            of(1, (0, 1)),
            of(1, (2, 1)),
            of(1, (1, MAX_GROUP + 1)),
        ] {
            assert!(checked(lists).is_err());
        }
        let many = vec![of(1, (1, 1)).remove(0); MAX_LISTS + 1];
        assert!(checked(many).is_err());
    }
}
