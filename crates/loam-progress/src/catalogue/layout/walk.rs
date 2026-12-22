//! The walks of the layout, over an arena of the shown advancements.
//!
//! Every index is made by [`Tree::new`], so indexing cannot fail.

use super::super::{AdvIdx, Advancement};

#[derive(Default)]
struct Node {
    advancement: u32,
    parent: usize,
    previous: Option<usize>,
    number: usize,
    children: Vec<usize>,
    ancestor: usize,
    thread: Option<usize>,
    depth: u32,
    y: f32,
    modifier: f32,
    change: f32,
    shift: f32,
}

pub(super) struct Tree(Vec<Node>);

impl Tree {
    pub(super) fn new(advancements: &[Advancement], root: AdvIdx) -> Self {
        let mut tree = Self(vec![Node {
            advancement: root.0,
            number: 1,
            ..Node::default()
        }]);
        tree.add_children(advancements, root, 0);
        tree
    }

    /// Adds the shown descendants of `adv` under node `parent`; a hidden
    /// advancement's children move up to it.
    fn add_children(&mut self, advancements: &[Advancement], adv: AdvIdx, parent: usize) {
        let Some(a) = advancements.get(adv.index()) else {
            return;
        };
        for &child in &a.children {
            let shown = advancements
                .get(child.index())
                .is_some_and(|c| c.display.is_some());
            if !shown {
                self.add_children(advancements, child, parent);
                continue;
            }
            let id = self.0.len();
            let node = Node {
                advancement: child.0,
                parent,
                previous: self.0[parent].children.last().copied(),
                number: self.0[parent].children.len() + 1,
                ancestor: id,
                depth: self.0[parent].depth + 1,
                ..Node::default()
            };
            self.0.push(node);
            self.0[parent].children.push(id);
            self.add_children(advancements, child, id);
        }
    }

    pub(super) fn layout(&mut self) -> impl Iterator<Item = (AdvIdx, f32, f32)> {
        self.first_walk(0);
        let mut min = self.0[0].y;
        self.second_walk(0, 0.0, &mut min);
        if min < 0.0 {
            self.0.iter_mut().for_each(|n| n.y -= min);
        }
        self.0.iter().map(|n| {
            // Depths are at most a few hundred, so the conversion is exact.
            let x = f32::from(u16::try_from(n.depth).unwrap_or(u16::MAX));
            (AdvIdx(n.advancement), x, n.y)
        })
    }

    fn first_walk(&mut self, v: usize) {
        let children = self.0[v].children.clone();
        let previous = self.0[v].previous;
        let after_previous = previous.map(|p| self.0[p].y + 1.0);
        let (Some(&first), Some(&last)) = (children.first(), children.last()) else {
            self.0[v].y = after_previous.unwrap_or(0.0);
            return;
        };
        let mut default = first;
        for &child in &children {
            self.first_walk(child);
            default = self.apportion(child, default);
        }
        self.execute_shifts(&children);
        let middle = f32::midpoint(self.0[first].y, self.0[last].y);
        match after_previous {
            Some(y) => {
                self.0[v].y = y;
                self.0[v].modifier = y - middle;
            }
            None => self.0[v].y = middle,
        }
    }

    fn second_walk(&mut self, v: usize, sum: f32, min: &mut f32) {
        self.0[v].y += sum;
        *min = min.min(self.0[v].y);
        let below = sum + self.0[v].modifier;
        for child in self.0[v].children.clone() {
            self.second_walk(child, below, min);
        }
    }

    fn execute_shifts(&mut self, children: &[usize]) {
        let (mut shift, mut change) = (0.0, 0.0);
        for &c in children.iter().rev() {
            let node = &mut self.0[c];
            node.y += shift;
            node.modifier += shift;
            change += node.change;
            shift += node.shift + change;
        }
    }

    fn next(&self, v: usize) -> Option<usize> {
        self.0[v]
            .thread
            .or_else(|| self.0[v].children.last().copied())
    }

    fn prev(&self, v: usize) -> Option<usize> {
        self.0[v]
            .thread
            .or_else(|| self.0[v].children.first().copied())
    }

    /// Pushes the subtree of `v` below its left siblings.
    fn apportion(&mut self, v: usize, mut default: usize) -> usize {
        let Some(sibling) = self.0[v].previous else {
            return default;
        };
        let parent = self.0[v].parent;
        let (mut inner_right, mut outer_right) = (v, v);
        let mut inner_left = sibling;
        let mut outer_left = self.0[parent].children[0];
        let mut sum_right_in = self.0[v].modifier;
        let mut sum_right_out = sum_right_in;
        let mut sum_left_in = self.0[inner_left].modifier;
        let mut sum_left_out = self.0[outer_left].modifier;
        while let (Some(il), Some(ir)) = (self.next(inner_left), self.prev(inner_right)) {
            (inner_left, inner_right) = (il, ir);
            outer_left = self.prev(outer_left).unwrap_or(outer_left);
            outer_right = self.next(outer_right).unwrap_or(outer_right);
            self.0[outer_right].ancestor = v;
            let shift = self.0[il].y + sum_left_in - (self.0[ir].y + sum_right_in) + 1.0;
            if shift > 0.0 {
                let ancestor = self.0[il].ancestor;
                let left = if self.0[parent].children.contains(&ancestor) {
                    ancestor
                } else {
                    default
                };
                self.move_subtree(left, v, shift);
                sum_right_in += shift;
                sum_right_out += shift;
            }
            sum_left_in += self.0[inner_left].modifier;
            sum_right_in += self.0[inner_right].modifier;
            sum_left_out += self.0[outer_left].modifier;
            sum_right_out += self.0[outer_right].modifier;
        }
        if let (Some(t), None) = (self.next(inner_left), self.next(outer_right)) {
            self.0[outer_right].thread = Some(t);
            self.0[outer_right].modifier += sum_left_in - sum_right_out;
        } else if let (Some(t), None) = (self.prev(inner_right), self.prev(outer_left)) {
            self.0[outer_left].thread = Some(t);
            self.0[outer_left].modifier += sum_right_in - sum_left_out;
            default = v;
        }
        default
    }

    fn move_subtree(&mut self, left: usize, right: usize, shift: f32) {
        let between = self.0[right].number.saturating_sub(self.0[left].number);
        if between > 0 {
            let each = shift / f32::from(u16::try_from(between).unwrap_or(u16::MAX));
            self.0[right].change -= each;
            self.0[left].change += each;
        }
        let node = &mut self.0[right];
        node.shift += shift;
        node.y += shift;
        node.modifier += shift;
    }
}
