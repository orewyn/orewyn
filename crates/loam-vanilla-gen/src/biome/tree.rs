//! `Climate.RTree`: the search tree over the parameter points, built and searched as vanilla does.

use std::sync::Arc;

use super::parameters::{Parameter, ParameterPoint};
use crate::data::DataError;

const CHILDREN_PER_NODE: usize = 19;
const DIMENSIONS: usize = 7;

pub(super) enum Node {
    Leaf {
        space: [Parameter; 7],
        value: usize,
    },
    Sub {
        space: [Parameter; 7],
        children: Vec<usize>,
    },
}

impl Node {
    fn space(&self) -> &[Parameter; 7] {
        match self {
            Self::Leaf { space, .. } | Self::Sub { space, .. } => space,
        }
    }

    /// The squared distance to `target`, or `None` as soon as it cannot be below `bound`.
    pub(super) fn distance_below(&self, target: &[i64; 7], bound: i64) -> Option<i64> {
        let mut total = 0;
        for (p, t) in self.space().iter().zip(target) {
            let d = p.distance(*t);
            total += d * d;
            if total >= bound {
                return None;
            }
        }
        Some(total)
    }
}

/// A multi-noise biome source: the entries and their search tree.
pub struct BiomeSource {
    pub(super) nodes: Vec<Node>,
    pub(super) root: usize,
    pub(super) biomes: Vec<Arc<str>>,
}

impl BiomeSource {
    /// Builds the tree for `entries`, in order.
    ///
    /// # Errors
    /// When there are no entries.
    pub fn new(entries: &[(String, ParameterPoint)]) -> Result<Self, DataError> {
        if entries.is_empty() {
            return Err(DataError::invalid(
                "a biome source needs at least one entry",
            ));
        }
        let mut nodes = Vec::new();
        let mut leaves = Vec::new();
        for (i, (_, point)) in entries.iter().enumerate() {
            nodes.push(Node::Leaf {
                space: point.space,
                value: i,
            });
            leaves.push(i);
        }
        let root = build(&mut nodes, leaves);
        Ok(Self {
            nodes: reachable(nodes, root),
            root: 0,
            biomes: entries.iter().map(|(b, _)| Arc::from(b.as_str())).collect(),
        })
    }
}

#[allow(
    clippy::manual_midpoint,
    reason = "vanilla's `(min + max) / 2L` truncates toward zero; the quantized values cannot overflow"
)]
fn center(p: Parameter) -> i64 {
    (p.min + p.max) / 2
}

fn sort_dimension(nodes: &[Node], children: &mut [usize], dimension: usize, absolute: bool) {
    children.sort_by(|&a, &b| {
        for d in 0..DIMENSIONS {
            let dim = (dimension + d) % DIMENSIONS;
            let key = |n: usize| {
                let c = center(nodes[n].space()[dim]);
                if absolute { c.abs() } else { c }
            };
            let order = key(a).cmp(&key(b));
            if order.is_ne() {
                return order;
            }
        }
        std::cmp::Ordering::Equal
    });
}

fn bounds(nodes: &[Node], children: &[usize]) -> [Parameter; 7] {
    let mut out: [Option<Parameter>; 7] = [None; 7];
    for &c in children {
        for (d, slot) in out.iter_mut().enumerate() {
            *slot = Some(nodes[c].space()[d].span(*slot));
        }
    }
    out.map(|p| p.unwrap_or(Parameter { min: 0, max: 0 }))
}

fn cost(space: &[Parameter; 7]) -> i64 {
    space.iter().map(|p| (p.max - p.min).abs()).sum()
}

fn new_sub(nodes: &mut Vec<Node>, children: Vec<usize>) -> usize {
    let space = bounds(nodes, &children);
    nodes.push(Node::Sub { space, children });
    nodes.len() - 1
}

/// `bucketize`: groups sorted nodes into runs of the size that the tree level needs.
fn bucketize(nodes: &mut Vec<Node>, sorted: &[usize]) -> Vec<usize> {
    let mut buckets = Vec::new();
    let mut run = Vec::new();
    // `Math.pow(19, Math.floor(Math.log(n - 0.01) / Math.log(19)))`
    let exponent = (crate::math::log(sorted.len() as f64 - 0.01)
        / crate::math::log(CHILDREN_PER_NODE as f64))
    .floor();
    let expected = (CHILDREN_PER_NODE as f64).powf(exponent) as usize;
    for &node in sorted {
        run.push(node);
        if run.len() >= expected {
            buckets.push(new_sub(nodes, std::mem::take(&mut run)));
        }
    }
    if !run.is_empty() {
        buckets.push(new_sub(nodes, run));
    }
    buckets
}

fn build(nodes: &mut Vec<Node>, mut children: Vec<usize>) -> usize {
    if children.len() == 1 {
        return children[0];
    }
    if children.len() <= CHILDREN_PER_NODE {
        children.sort_by_key(|&c| {
            nodes[c]
                .space()
                .iter()
                .map(|p| center(*p).abs())
                .sum::<i64>()
        });
        return new_sub(nodes, children);
    }
    let mut best: Option<(i64, usize, Vec<usize>)> = None;
    for d in 0..DIMENSIONS {
        sort_dimension(nodes, &mut children, d, false);
        let buckets = bucketize(nodes, &children);
        let total: i64 = buckets.iter().map(|&b| cost(nodes[b].space())).sum();
        if best.as_ref().is_none_or(|(c, _, _)| *c > total) {
            best = Some((total, d, buckets));
        }
    }
    let Some((_, dimension, mut buckets)) = best else {
        return children[0];
    };
    sort_dimension(nodes, &mut buckets, dimension, true);
    let subtrees: Vec<usize> = buckets
        .into_iter()
        .map(|b| {
            let inner = match &nodes[b] {
                Node::Sub { children, .. } => children.clone(),
                Node::Leaf { .. } => vec![b],
            };
            build(nodes, inner)
        })
        .collect();
    new_sub(nodes, subtrees)
}

/// The nodes that `root` reaches, the root first and the children of a node side by side in
/// their order. [`build`] tries every dimension at every level and leaves the nodes of the
/// ones it drops, which for the overworld are more than half of all nodes.
fn reachable(nodes: Vec<Node>, root: usize) -> Vec<Node> {
    let mut old: Vec<Option<Node>> = nodes.into_iter().map(Some).collect();
    let mut out: Vec<Node> = old
        .get_mut(root)
        .and_then(Option::take)
        .into_iter()
        .collect();
    let mut at = 0;
    while at < out.len() {
        if let Node::Sub { children, .. } = &mut out[at] {
            let mut kept = std::mem::take(children);
            for child in &mut kept {
                // A tree: every node has one parent, so it is still in `old`.
                if let Some(node) = old.get_mut(*child).and_then(Option::take) {
                    *child = out.len();
                    out.push(node);
                }
            }
            kept.shrink_to_fit();
            if let Node::Sub { children, .. } = &mut out[at] {
                *children = kept;
            }
        }
        at += 1;
    }
    out.shrink_to_fit();
    out
}
