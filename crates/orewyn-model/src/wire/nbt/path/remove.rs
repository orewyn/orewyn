//! `data remove`.

use super::NbtPath;
use super::node::{Node, matches_element};
use super::seq;
use super::walk::walk;
use crate::wire::nbt::{Nbt, NbtCompound};

impl NbtPath {
    /// Removes what the path selects and returns how many tags went. The root path
    /// removes nothing.
    pub fn remove(&self, root: &mut NbtCompound) -> usize {
        let Some((last, parents)) = self.nodes.split_last() else {
            return 0;
        };
        let mut tree = Nbt::Compound(std::mem::take(root));
        let mut removed = 0;
        walk(&mut tree, parents, None, &mut |parent| {
            removed += from(parent, last);
        });
        if let Nbt::Compound(tree) = tree {
            *root = tree;
        }
        removed
    }
}

fn from(parent: &mut Nbt, node: &Node) -> usize {
    match node {
        Node::Root(_) => 0,
        Node::Key { name, filter } => {
            let Nbt::Compound(compound) = parent else {
                return 0;
            };
            let selected = compound
                .get(name)
                .is_some_and(|c| filter.as_ref().is_none_or(|f| matches_element(f, c)));
            usize::from(selected && compound.remove(name).is_some())
        }
        Node::All => seq::retain(parent, |_, _| false),
        Node::Index(index) => match seq::position(parent, *index) {
            Some(gone) => seq::retain(parent, |at, _| at != gone),
            None => 0,
        },
        Node::Match(pattern) => seq::retain(parent, |_, item| {
            item.is_none_or(|i| !matches_element(pattern, i))
        }),
    }
}
