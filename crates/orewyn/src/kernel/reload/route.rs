//! Where saved state goes when the copies of a plugin change
//! ([ADR 0078](../../../docs/adr/0078-routing-state-on-a-scope-change.md)).
//!
//! The function is pure: the entries and the owners in, one list of entries
//! for each owner out. Each entry reaches exactly one owner, or is dropped,
//! or is refused.

use std::collections::BTreeSet;

use crate::plugin::Scope;

use super::{StateEntry, StateKey};

/// What one new copy owns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner {
    /// The scope of the copy.
    pub scope: Scope,
    /// The world of the copy; empty at instance scope.
    pub world: String,
    /// At region scope, the sections of the copy's region.
    pub sections: BTreeSet<(i32, i32)>,
}

/// The result of routing.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Routed {
    /// The entries of each owner, in the order of the owners.
    pub per_copy: Vec<Vec<StateEntry>>,
    /// Entries for a world or section that has no copy.
    pub dropped: Vec<StateEntry>,
    /// `instance` entries that no instance copy can take.
    pub refused: Vec<StateEntry>,
}

/// Gives each entry to the one owner that owns its key.
///
/// - An instance copy owns every key.
/// - A world copy owns its world's `world` key and the sections of its world.
/// - A region copy owns the sections of its region. The `world` key of a
///   world with only region copies goes to the first of them.
/// - An `instance` key needs an instance copy, or the entry is refused.
#[must_use]
pub fn route(entries: Vec<StateEntry>, owners: &[Owner]) -> Routed {
    let mut out = Routed {
        per_copy: vec![Vec::new(); owners.len()],
        ..Routed::default()
    };
    for e in entries {
        match target(&e.key, owners) {
            Target::Copy(i) => {
                if let Some(list) = out.per_copy.get_mut(i) {
                    list.push(e);
                }
            }
            Target::Refuse => out.refused.push(e),
            Target::Drop => out.dropped.push(e),
        }
    }
    out
}

enum Target {
    Copy(usize),
    Refuse,
    Drop,
}

fn target(key: &StateKey, owners: &[Owner]) -> Target {
    if let Some(i) = owners.iter().position(|o| o.scope == Scope::Instance) {
        return Target::Copy(i);
    }
    let found = match key {
        StateKey::Instance => return Target::Refuse,
        StateKey::World(w) => owners
            .iter()
            .position(|o| o.scope == Scope::World && &o.world == w)
            .or_else(|| owners.iter().position(|o| &o.world == w)),
        StateKey::Section { world, x, z } => owners
            .iter()
            .position(|o| o.scope == Scope::World && &o.world == world)
            .or_else(|| {
                owners.iter().position(|o| {
                    o.scope == Scope::Region && &o.world == world && o.sections.contains(&(*x, *z))
                })
            }),
    };
    found.map_or(Target::Drop, Target::Copy)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(key: StateKey) -> StateEntry {
        StateEntry {
            key,
            bytes: vec![1],
        }
    }

    fn owner(scope: Scope, world: &str, sections: &[(i32, i32)]) -> Owner {
        Owner {
            scope,
            world: world.to_owned(),
            sections: sections.iter().copied().collect(),
        }
    }

    #[test]
    fn an_instance_copy_takes_everything() {
        let owners = [owner(Scope::Instance, "", &[])];
        let r = route(
            vec![
                entry(StateKey::Instance),
                entry(StateKey::World("a".into())),
            ],
            &owners,
        );
        assert_eq!(r.per_copy[0].len(), 2);
    }

    #[test]
    fn a_world_entry_goes_to_its_world() {
        let owners = [owner(Scope::World, "a", &[]), owner(Scope::World, "b", &[])];
        let r = route(vec![entry(StateKey::World("b".into()))], &owners);
        assert!(r.per_copy[0].is_empty());
        assert_eq!(r.per_copy[1].len(), 1);
    }

    #[test]
    fn an_instance_entry_cannot_go_to_a_world_copy() {
        let owners = [owner(Scope::World, "a", &[])];
        let r = route(vec![entry(StateKey::Instance)], &owners);
        assert_eq!(r.refused.len(), 1);
        assert!(r.per_copy[0].is_empty());
    }

    #[test]
    fn a_section_goes_to_the_region_that_holds_it() {
        let owners = [
            owner(Scope::Region, "a", &[(0, 0)]),
            owner(Scope::Region, "a", &[(5, 5)]),
        ];
        let key = StateKey::Section {
            world: "a".into(),
            x: 5,
            z: 5,
        };
        let r = route(vec![entry(key)], &owners);
        assert_eq!(r.per_copy[1].len(), 1);
    }

    #[test]
    fn state_of_a_world_without_a_copy_is_dropped() {
        let owners = [owner(Scope::World, "a", &[])];
        let r = route(vec![entry(StateKey::World("gone".into()))], &owners);
        assert_eq!(r.dropped.len(), 1);
    }
}
