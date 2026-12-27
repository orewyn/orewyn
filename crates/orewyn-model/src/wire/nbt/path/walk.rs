//! Visits the tags that a path selects, to change them, and creates missing ones.

use super::node::{Node, matches, matches_element};
use super::seq;
use crate::wire::nbt::Nbt;

/// Calls `act` on every tag that `nodes` select under `tag`. With `end`, missing tags are
/// created as vanilla does, and `end` is what a missing last one starts as.
pub(super) fn walk(
    tag: &mut Nbt,
    nodes: &[Node],
    end: Option<&Nbt>,
    act: &mut dyn FnMut(&mut Nbt),
) {
    let Some((node, rest)) = nodes.split_first() else {
        act(tag);
        return;
    };
    let filler = end.map(|end| rest.first().map_or_else(|| end.clone(), Node::container));
    step(tag, node, filler, &mut |child| walk(child, rest, end, act));
}

fn step(tag: &mut Nbt, node: &Node, filler: Option<Nbt>, act: &mut dyn FnMut(&mut Nbt)) {
    match node {
        Node::Root(pattern) => {
            if matches_element(pattern, tag) {
                act(tag);
            }
        }
        Node::Key { name, filter } => {
            let Nbt::Compound(compound) = tag else { return };
            if let Some(filler) = filler
                && compound.get(name).is_none()
            {
                let new = filter.clone().map_or(filler, Nbt::Compound);
                compound.insert(name.clone(), new);
            }
            if let Some(child) = compound.get_mut(name)
                && filter.as_ref().is_none_or(|f| matches_element(f, child))
            {
                act(child);
            }
        }
        Node::All => {
            if let Some(filler) = filler
                && seq::len(tag) == Some(0)
            {
                seq::push(tag, &filler);
            }
            for at in 0..seq::len(tag).unwrap_or_default() {
                element(tag, at, act);
            }
        }
        Node::Index(index) => {
            if let Some(at) = seq::position(tag, *index) {
                element(tag, at, act);
            }
        }
        Node::Match(pattern) => {
            let Nbt::List(list) = tag else { return };
            let found = list.items.iter().any(|i| matches_element(pattern, i));
            if filler.is_some() && !found {
                seq::push(tag, &Nbt::Compound(pattern.clone()));
            }
            let Nbt::List(list) = tag else { return };
            for item in list.compounds_mut().filter(|c| matches(pattern, c)) {
                // A compound stays a compound, so the list keeps its type.
                let mut child = Nbt::Compound(std::mem::take(item));
                act(&mut child);
                if let Nbt::Compound(child) = child {
                    *item = child;
                }
            }
        }
    }
}

/// Visits one element. An element of an array is a copy: nothing can change inside a number.
fn element(sequence: &mut Nbt, at: usize, act: &mut dyn FnMut(&mut Nbt)) {
    if let Nbt::List(list) = sequence {
        if let Some(item) = list.items.get_mut(at) {
            act(item);
        }
    } else if let Some(mut item) = seq::item(sequence, at) {
        act(&mut item);
    }
}
