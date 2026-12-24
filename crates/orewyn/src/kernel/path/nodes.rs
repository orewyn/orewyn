//! The search nodes and the open set: vanilla's `Node` and `BinaryHeap`.
//! The heap's tie order decides which of two equal paths wins, so it is a
//! port and not `std::collections::BinaryHeap`.

use orewyn_shared::world::BlockPos;

use super::PathType;
use super::table::{PosMap, pack};

/// No node, or not in the heap.
pub(super) const NONE: u32 = u32::MAX;

#[derive(Debug, Clone, Copy)]
pub(super) struct Node {
    pub pos: BlockPos,
    pub g: f32,
    pub f: f32,
    pub walked: f32,
    pub malus: f32,
    pub parent: u32,
    pub heap: u32,
    pub kind: PathType,
    pub closed: bool,
}

/// Euclidean distance between two blocks, in Java's `float` arithmetic.
#[allow(
    clippy::cast_precision_loss,
    reason = "vanilla does this in float; block differences are small"
)]
pub(super) fn distance(a: BlockPos, b: BlockPos) -> f32 {
    let delta = [b.x - a.x, b.y - a.y, b.z - a.z].map(|d| d as f32);
    delta.iter().map(|d| d * d).sum::<f32>().sqrt()
}

/// Manhattan distance between two blocks, as a `float`.
#[allow(
    clippy::cast_precision_loss,
    reason = "vanilla returns a float; block differences are small"
)]
pub(super) fn manhattan(a: BlockPos, b: BlockPos) -> f32 {
    ((b.x - a.x).abs() + (b.y - a.y).abs() + (b.z - a.z).abs()) as f32
}

/// The arena of one search.
#[derive(Debug, Default)]
pub(super) struct Nodes {
    pub list: Vec<Node>,
    index: PosMap,
    heap: Vec<u32>,
}

impl Nodes {
    pub(super) fn clear(&mut self) {
        self.list.clear();
        self.index.clear();
        self.heap.clear();
    }

    /// The node at `pos`, created on first use (`NodeEvaluator.getNode`).
    pub(super) fn get(&mut self, pos: BlockPos) -> u32 {
        let key = pack(pos);
        if let Some(i) = self.index.get(key) {
            return i;
        }
        let i = u32::try_from(self.list.len()).unwrap_or(NONE - 1);
        self.index.insert(key, i);
        self.list.push(Node {
            pos,
            g: 0.0,
            f: 0.0,
            walked: 0.0,
            malus: 0.0,
            parent: NONE,
            heap: NONE,
            kind: PathType::Blocked,
            closed: false,
        });
        i
    }

    pub(super) fn node(&self, i: u32) -> &Node {
        &self.list[i as usize]
    }

    pub(super) fn node_mut(&mut self, i: u32) -> &mut Node {
        &mut self.list[i as usize]
    }

    pub(super) fn push(&mut self, i: u32) {
        let at = self.heap.len();
        self.heap.push(i);
        self.up(at);
    }

    pub(super) fn pop(&mut self) -> Option<u32> {
        let last = self.heap.pop()?;
        let Some(&top) = self.heap.first() else {
            self.node_mut(last).heap = NONE;
            return Some(last);
        };
        self.heap[0] = last;
        self.down(0);
        self.node_mut(top).heap = NONE;
        Some(top)
    }

    pub(super) fn change_cost(&mut self, i: u32, cost: f32) {
        let old = self.node(i).f;
        let at = self.node(i).heap as usize;
        self.node_mut(i).f = cost;
        if cost < old {
            self.up(at);
        } else {
            self.down(at);
        }
    }

    fn place(&mut self, at: usize, i: u32) {
        self.heap[at] = i;
        self.node_mut(i).heap = u32::try_from(at).unwrap_or(NONE);
    }

    fn up(&mut self, mut at: usize) {
        let i = self.heap[at];
        let cost = self.node(i).f;
        while at > 0 {
            let above = (at - 1) >> 1;
            let parent = self.heap[above];
            if cost >= self.node(parent).f {
                break;
            }
            self.place(at, parent);
            at = above;
        }
        self.place(at, i);
    }

    fn down(&mut self, mut at: usize) {
        let i = self.heap[at];
        let cost = self.node(i).f;
        loop {
            let left = 1 + (at << 1);
            if left >= self.heap.len() {
                break;
            }
            let left_cost = self.node(self.heap[left]).f;
            let right = self.heap.get(left + 1);
            let right_cost = right.map_or(f32::INFINITY, |&r| self.node(r).f);
            let (child, child_cost) = if left_cost < right_cost {
                (left, left_cost)
            } else {
                (left + 1, right_cost)
            };
            if child_cost >= cost {
                break;
            }
            let moved = self.heap[child];
            self.place(at, moved);
            at = child;
        }
        self.place(at, i);
    }
}
