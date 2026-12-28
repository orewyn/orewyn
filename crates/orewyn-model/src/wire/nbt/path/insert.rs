//! `data modify ... insert`, `append` and `prepend`.

use super::seq;
use super::walk::walk;
use super::{NbtPath, PathError, Reason};
use crate::wire::nbt::{Nbt, NbtCompound, NbtList};

impl NbtPath {
    /// Inserts `value` at `index` into every list and array that the path selects, creating
    /// missing ones as vanilla does. A negative index counts from the end: -1 appends.
    /// Returns how many changed; one that cannot hold the value stays. On an error `root`
    /// stays as it was.
    ///
    /// # Errors
    ///
    /// A selected tag is no list, the index is outside it, no parent exists, or the data
    /// nests too deeply.
    pub fn insert(
        &self,
        root: &mut NbtCompound,
        index: i32,
        value: &Nbt,
    ) -> Result<usize, PathError> {
        self.check_depth(value)?;
        let mut tree = Nbt::Compound(root.clone());
        let (mut reached, mut changed, mut fault) = (0, 0, None);
        let empty = Nbt::List(NbtList::default());
        walk(&mut tree, &self.nodes, Some(&empty), &mut |target| {
            reached += 1;
            match position(target, index) {
                Ok(at) => changed += usize::from(seq::insert(target, at, value)),
                Err(why) => fault = Some(why),
            }
        });
        if reached == 0 {
            return Err(Reason::NothingFound.into());
        }
        if let Some(why) = fault {
            return Err(why.into());
        }
        if let Nbt::Compound(tree) = tree {
            *root = tree;
        }
        Ok(changed)
    }
}

/// Where `index` inserts into the sequence: its end is a place too.
fn position(sequence: &Nbt, index: i32) -> Result<usize, Reason> {
    let len = seq::len(sequence).ok_or(Reason::NotList)?;
    let from_end = usize::try_from(index.unsigned_abs()).map_err(|_| Reason::BadIndex)?;
    let at = if index < 0 {
        (len + 1).checked_sub(from_end)
    } else {
        Some(from_end)
    };
    at.filter(|at| *at <= len).ok_or(Reason::BadIndex)
}
