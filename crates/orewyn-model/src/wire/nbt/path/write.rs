//! `data modify ... set value` and `merge value`.

use super::node::{Node, matches_element};
use super::seq;
use super::walk::walk;
use super::{NbtPath, PathError, Reason};
use crate::wire::nbt::{MAX_DEPTH, Nbt, NbtCompound};

impl NbtPath {
    /// Deep-merges `value` into every compound that the path selects, creating missing
    /// parents as vanilla does. Returns how many compounds changed. On an error `root`
    /// stays as it was.
    ///
    /// # Errors
    ///
    /// A selected tag is no compound, no parent exists, or the data nests too deeply.
    pub fn merge(&self, root: &mut NbtCompound, value: &NbtCompound) -> Result<usize, PathError> {
        let value_tag = Nbt::Compound(value.clone());
        self.check_depth(&value_tag)?;
        let empty = Nbt::Compound(NbtCompound::new());
        let (last, parents) = match self.nodes.split_last() {
            Some((last, parents)) => (std::slice::from_ref(last), parents),
            None => (&[][..], &[][..]),
        };
        let container = last.first().map_or_else(|| empty.clone(), Node::container);
        let mut tree = Nbt::Compound(root.clone());
        let (mut reached, mut changed, mut wrong) = (0, 0, false);
        walk(&mut tree, parents, Some(&container), &mut |parent| {
            reached += 1;
            walk(parent, last, Some(&empty), &mut |target| {
                if let Nbt::Compound(target) = target {
                    let before = target.clone();
                    merge_compounds(target, value);
                    changed += usize::from(*target != before);
                } else {
                    wrong = true;
                }
            });
        });
        if reached == 0 {
            return Err(Reason::NothingFound.into());
        }
        if wrong {
            return Err(Reason::NotCompound.into());
        }
        if let Nbt::Compound(tree) = tree {
            *root = tree;
        }
        Ok(changed)
    }

    /// Sets every tag that the path selects to `value`, creating missing parents as
    /// vanilla does. Returns how many changed. On an error `root` stays as it was.
    ///
    /// # Errors
    ///
    /// The value or a parent has the wrong type, no parent exists, or the data nests too
    /// deeply.
    pub fn set(&self, root: &mut NbtCompound, value: &Nbt) -> Result<usize, PathError> {
        self.check_depth(value)?;
        let Some((last, parents)) = self.nodes.split_last() else {
            let Nbt::Compound(value) = value else {
                return Err(Reason::Mismatch.into());
            };
            let changed = !same(&Nbt::Compound(root.clone()), &Nbt::Compound(value.clone()));
            root.clone_from(value);
            return Ok(usize::from(changed));
        };
        let mut tree = Nbt::Compound(root.clone());
        let (mut reached, mut changed, mut failed) = (0, 0, None);
        walk(&mut tree, parents, Some(&last.container()), &mut |parent| {
            reached += 1;
            match set_in(parent, last, value) {
                Ok(count) => changed += count,
                Err(error) => failed = Some(error),
            }
        });
        if reached == 0 {
            return Err(Reason::NothingFound.into());
        }
        if let Some(error) = failed {
            return Err(error);
        }
        if let Nbt::Compound(tree) = tree {
            *root = tree;
        }
        Ok(changed)
    }

    /// Vanilla's limit on the depth of the path and the value together.
    fn check_depth(&self, value: &Nbt) -> Result<(), PathError> {
        if too_deep(value, self.nodes.len()) {
            Err(Reason::TooDeep.into())
        } else {
            Ok(())
        }
    }
}

fn too_deep(value: &Nbt, depth: usize) -> bool {
    depth >= MAX_DEPTH
        || match value {
            Nbt::Compound(c) => c.iter().any(|(_, v)| too_deep(v, depth + 1)),
            Nbt::List(l) => l.items().iter().any(|v| too_deep(v, depth + 1)),
            _ => false,
        }
}

fn merge_compounds(into: &mut NbtCompound, from: &NbtCompound) {
    for (name, value) in from.iter() {
        match (into.get_mut(name), value) {
            (Some(Nbt::Compound(into)), Nbt::Compound(from)) => merge_compounds(into, from),
            _ => into.insert(name, value.clone()),
        }
    }
}

/// Equality as vanilla has it: the order of the names in a compound does not count.
fn same(a: &Nbt, b: &Nbt) -> bool {
    match (a, b) {
        (Nbt::Compound(a), Nbt::Compound(b)) => {
            a.iter().count() == b.iter().count()
                && a.iter().all(|(n, v)| b.get(n).is_some_and(|w| same(v, w)))
        }
        (Nbt::List(a), Nbt::List(b)) => {
            a.items().len() == b.items().len()
                && a.items().iter().zip(b.items()).all(|(a, b)| same(a, b))
        }
        _ => a == b,
    }
}

/// The last step of `set`, on one parent.
fn set_in(parent: &mut Nbt, node: &Node, value: &Nbt) -> Result<usize, PathError> {
    match node {
        Node::Root(_) => Ok(0),
        Node::Key { name, filter } => {
            let Nbt::Compound(compound) = parent else {
                return Err(Reason::Mismatch.into());
            };
            let old = compound.get(name);
            let selected = filter
                .as_ref()
                .is_none_or(|f| old.is_some_and(|o| matches_element(f, o)));
            if !selected || old.is_some_and(|o| same(o, value)) {
                return Ok(0);
            }
            compound.insert(name.clone(), value.clone());
            Ok(1)
        }
        _ if seq::len(parent).is_none() => Err(Reason::Mismatch.into()),
        Node::All => set_all(parent, value),
        Node::Index(index) => match seq::position(parent, *index) {
            Some(at) => set_at(parent, at, value),
            None => Ok(0),
        },
        Node::Match(pattern) => {
            let Nbt::List(list) = parent else {
                return Err(Reason::Mismatch.into());
            };
            if list.items().is_empty() {
                return pushed(seq::push(parent, value)).map(|()| 1);
            }
            (0..list.items().len()).try_fold(0, |sum, at| {
                let selected = seq::item(parent, at).is_some_and(|i| matches_element(pattern, &i));
                Ok(sum
                    + if selected {
                        set_at(parent, at, value)?
                    } else {
                        0
                    })
            })
        }
    }
}

fn pushed(done: bool) -> Result<(), PathError> {
    if done {
        Ok(())
    } else {
        Err(Reason::Mismatch.into())
    }
}

fn set_at(sequence: &mut Nbt, at: usize, value: &Nbt) -> Result<usize, PathError> {
    if seq::item(sequence, at).is_some_and(|old| same(&old, value)) {
        return Ok(0);
    }
    pushed(seq::replace(sequence, at, value)).map(|()| 1)
}

/// `[]` set: every element becomes the value, so a list may change its type.
fn set_all(sequence: &mut Nbt, value: &Nbt) -> Result<usize, PathError> {
    let len = seq::len(sequence).unwrap_or_default();
    let equal = (0..len)
        .filter(|at| seq::item(sequence, *at).is_some_and(|old| same(&old, value)))
        .count();
    if len > 0 && equal == len {
        return Ok(0);
    }
    seq::retain(sequence, |_, _| false);
    for _ in 0..len.max(1) {
        pushed(seq::push(sequence, value))?;
    }
    Ok((len - equal).max(1))
}
