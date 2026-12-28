//! The block tags that give a state its path type, as vanilla's `getPathTypeFromState`
//! asks them.

use std::collections::{BTreeMap, BTreeSet};

use orewyn_datapack::Tags;

use super::PathType;

/// The tags of `PathType`, in vanilla's order: the first that has the block decides.
const BY_TAG: [(PathType, &str); 9] = [
    (PathType::Open, "pathfinding/open"),
    (PathType::DropDown, "pathfinding/drop_down"),
    (PathType::PowderSnow, "pathfinding/powder_snow"),
    (PathType::Rail, "pathfinding/rails"),
    (PathType::Damaging, "pathfinding/damaging"),
    (PathType::Leaves, "pathfinding/leaves"),
    (PathType::Sticky, "pathfinding/sticky"),
    (PathType::AvoidInAir, "pathfinding/avoid_in_air"),
    (PathType::DamageCautious, "pathfinding/damage_cautious"),
];

fn members<'a>(tags: &'a Tags, tag: &str) -> BTreeSet<&'a str> {
    let found = tags.members("block", tag).into_iter().flatten();
    found.map(String::as_str).collect()
}

/// What the block tags say about path types, by block name.
pub(super) struct PathTags<'a> {
    by_tag: BTreeMap<&'a str, PathType>,
    fire: BTreeSet<&'a str>,
    fences: BTreeSet<&'a str>,
}

impl<'a> PathTags<'a> {
    pub(super) fn new(tags: &'a Tags) -> Self {
        let mut by_tag = BTreeMap::new();
        for (kind, tag) in BY_TAG {
            for block in members(tags, tag) {
                by_tag.entry(block).or_insert(kind);
            }
        }
        let mut fences = members(tags, "fences");
        fences.extend(members(tags, "walls"));
        Self {
            by_tag,
            fire: members(tags, "fire"),
            fences,
        }
    }

    /// The type of `block`, which is `untagged` when it is in no block tag.
    pub(super) fn apply(&self, block: &str, untagged: PathType) -> PathType {
        if let Some(&kind) = self.by_tag.get(block) {
            return kind;
        }
        match untagged {
            PathType::Lava | PathType::Fire => untagged,
            _ if self.fire.contains(block) => PathType::Fire,
            PathType::DoorOpen | PathType::DoorWoodClosed | PathType::DoorIronClosed => untagged,
            _ if self.fences.contains(block) => PathType::Fence,
            _ => untagged,
        }
    }
}
