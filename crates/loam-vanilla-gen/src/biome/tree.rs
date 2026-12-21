//! `Climate.RTree`: the search tree over the parameter points, built and searched as vanilla does.

use super::parameters::{Parameter, ParameterPoint, TargetPoint};
use crate::data::DataError;

const CHILDREN_PER_NODE: usize = 19;
const DIMENSIONS: usize = 7;

enum Node {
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

    fn distance(&self, target: &[i64; 7]) -> i64 {
        let mut total = 0;
        for (p, t) in self.space().iter().zip(target) {
            let d = p.distance(*t);
            total += d * d;
        }
        total
    }
}

/// The last leaf a search found. Vanilla keeps it per thread and starts the next search
/// from it, which only matters for exact ties.
// ponytail: the caller owns the memory, so a chunk's biomes do not depend on which
// thread ran before. Upgrade path: none needed; vanilla's tie behaviour depends on thread
// order, so reference chunks that hit it are in the load-order exclusion list.
#[derive(Clone, Copy, Debug, Default)]
pub struct SearchMemory(Option<usize>);

/// A multi-noise biome source: the entries and their search tree.
pub struct BiomeSource {
    nodes: Vec<Node>,
    root: usize,
    biomes: Vec<String>,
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
            nodes,
            root,
            biomes: entries.iter().map(|(b, _)| b.clone()).collect(),
        })
    }

    /// Reads a biome parameter report (`reports/biome_parameters/overworld.json`).
    ///
    /// # Errors
    /// When the report is malformed.
    pub fn from_report(json: &serde_json::Value) -> Result<Self, DataError> {
        let list = json
            .get("biomes")
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| DataError::invalid("biome report: missing `biomes`"))?;
        let mut entries = Vec::with_capacity(list.len());
        for entry in list {
            let biome = entry
                .get("biome")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            let parameters = entry
                .get("parameters")
                .ok_or_else(|| DataError::invalid("biome report: entry without `parameters`"))?;
            entries.push((biome.to_owned(), ParameterPoint::from_json(parameters)?));
        }
        Self::new(&entries)
    }

    /// `findValue(target)`: the biome nearest to `target`.
    pub fn find(&self, target: TargetPoint, memory: &mut SearchMemory) -> &str {
        let array = target.array();
        let leaf = self.search(self.root, &array, memory.0);
        memory.0 = Some(leaf);
        match &self.nodes[leaf] {
            Node::Leaf { value, .. } => self.biomes.get(*value).map_or("", String::as_str),
            Node::Sub { .. } => "",
        }
    }

    fn search(&self, node: usize, target: &[i64; 7], candidate: Option<usize>) -> usize {
        match &self.nodes[node] {
            Node::Leaf { .. } => node,
            Node::Sub { children, .. } => {
                let mut min = candidate.map_or(i64::MAX, |c| self.nodes[c].distance(target));
                let mut closest = candidate;
                for &child in children {
                    let child_distance = self.nodes[child].distance(target);
                    if min > child_distance {
                        let leaf = self.search(child, target, closest);
                        let leaf_distance = if child == leaf {
                            child_distance
                        } else {
                            self.nodes[leaf].distance(target)
                        };
                        if min > leaf_distance {
                            min = leaf_distance;
                            closest = Some(leaf);
                        }
                    }
                }
                closest.unwrap_or(node)
            }
        }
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
