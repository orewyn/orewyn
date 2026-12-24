//! The iteration order of a Java `HashSet<BlockPos>`, which decides the order of random draws.
//!
//! A bucket is a chain in insertion order until it holds nine entries in a table of 64 or
//! more; then Java orders it with a red-black tree and moves the tree's root to the front of
//! the chain, and that order survives later resizes. Both are modelled here.

mod tree;

#[cfg(test)]
mod tests;

use crate::vanilla::worldgen::math::java;
use tree::Nodes;

/// The chain length that turns a bucket into a tree.
const TREEIFY: usize = 9;
/// Smaller tables grow instead of building a tree.
const MIN_TREE_CAPACITY: usize = 64;
/// A split half this short is a plain chain again.
const UNTREEIFY: usize = 6;

/// One bucket: its chain, and whether a tree orders it.
#[derive(Clone, Default)]
struct Bin {
    chain: Vec<usize>,
    tree: bool,
}

/// `HashMap.hash` of `BlockPos.hashCode`.
fn spread([x, y, z]: [i32; 3]) -> i32 {
    let hash = y
        .wrapping_add(z.wrapping_mul(31))
        .wrapping_mul(31)
        .wrapping_add(x);
    hash ^ (hash.cast_unsigned() >> 16).cast_signed()
}

/// The bits of a hash as a table index: `HashMap` masks them, the sign bit included.
fn slot(hash: i32) -> usize {
    java::wide_index(u64::from(hash.cast_unsigned()))
}

/// `positions` (distinct, in insertion order) in the order a `HashSet` iterates them.
pub(super) fn java_set_order(positions: &[[i32; 3]]) -> Vec<[i32; 3]> {
    let mut nodes = Nodes::new(positions.iter().map(|&p| spread(p)).collect());
    let mut bins = vec![Bin::default(); 16];
    for index in 0..positions.len() {
        let at = slot(nodes.hash(index)) & (bins.len() - 1);
        if bins[at].tree {
            nodes.put(&mut bins[at].chain, index);
        } else {
            bins[at].chain.push(index);
            if bins[at].chain.len() >= TREEIFY {
                if bins.len() < MIN_TREE_CAPACITY {
                    bins = resize(&mut nodes, bins);
                } else {
                    bins[at].tree = true;
                    nodes.treeify(&mut bins[at].chain);
                }
            }
        }
        if index + 1 > bins.len() / 4 * 3 {
            bins = resize(&mut nodes, bins);
        }
    }
    bins.iter()
        .flat_map(|bin| bin.chain.iter().map(|&i| positions[i]))
        .collect()
}

/// Doubles the table, splitting every bucket and keeping its order.
fn resize(nodes: &mut Nodes, bins: Vec<Bin>) -> Vec<Bin> {
    let old = bins.len();
    let mut next = vec![Bin::default(); old * 2];
    for (at, bin) in bins.into_iter().enumerate() {
        let (low, high): (Vec<usize>, Vec<usize>) = bin
            .chain
            .into_iter()
            .partition(|&i| slot(nodes.hash(i)) & old == 0);
        let split = !low.is_empty() && !high.is_empty();
        for (to, mut chain) in [(at, low), (at + old, high)] {
            let tree = bin.tree && chain.len() > UNTREEIFY;
            // A half that got every entry keeps its tree; a real split builds a new one.
            if tree && split {
                nodes.treeify(&mut chain);
            }
            next[to] = Bin { chain, tree };
        }
    }
    next
}
