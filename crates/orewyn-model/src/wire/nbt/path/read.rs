//! `data get`: the tags that a path selects.

use super::NbtPath;
use super::node::{Node, matches, matches_element};
use super::seq;
use crate::wire::nbt::{Nbt, NbtCompound};

impl NbtPath {
    /// Clones of every tag that the path selects, in order.
    #[must_use]
    pub fn get(&self, root: &NbtCompound) -> Vec<Nbt> {
        let mut out = Vec::new();
        in_compound(root, &self.nodes, &mut out);
        out
    }
}

fn in_compound(compound: &NbtCompound, nodes: &[Node], out: &mut Vec<Nbt>) {
    let Some((node, rest)) = nodes.split_first() else {
        out.push(Nbt::Compound(compound.clone()));
        return;
    };
    match node {
        Node::Root(pattern) if matches(pattern, compound) => in_compound(compound, rest, out),
        Node::Key { name, filter } => {
            let child = compound.get(name);
            if let Some(child) =
                child.filter(|c| filter.as_ref().is_none_or(|f| matches_element(f, c)))
            {
                in_tag(child, rest, out);
            }
        }
        _ => {}
    }
}

fn in_tag(tag: &Nbt, nodes: &[Node], out: &mut Vec<Nbt>) {
    let Some(node) = nodes.first() else {
        out.push(tag.clone());
        return;
    };
    let rest = nodes.get(1..).unwrap_or_default();
    match (node, tag) {
        (_, Nbt::Compound(compound)) => in_compound(compound, nodes, out),
        (Node::All, _) => {
            for at in 0..seq::len(tag).unwrap_or_default() {
                element(tag, at, rest, out);
            }
        }
        (Node::Index(index), _) => {
            if let Some(at) = seq::position(tag, *index) {
                element(tag, at, rest, out);
            }
        }
        (Node::Match(pattern), Nbt::List(list)) => {
            for item in list.items().iter().filter(|i| matches_element(pattern, i)) {
                in_tag(item, rest, out);
            }
        }
        _ => {}
    }
}

fn element(tag: &Nbt, at: usize, rest: &[Node], out: &mut Vec<Nbt>) {
    if let Nbt::List(list) = tag {
        if let Some(item) = list.items().get(at) {
            in_tag(item, rest, out);
        }
    } else if let Some(item) = seq::item(tag, at) {
        in_tag(&item, rest, out);
    }
}
