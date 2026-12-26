//! The red-black tree of a treeified bucket, as far as it decides the chain order.

/// The tree links of every entry, indexed like the positions.
pub(super) struct Nodes {
    hashes: Vec<i32>,
    links: Vec<Link>,
}

#[derive(Clone, Copy, Default)]
struct Link {
    parent: Option<usize>,
    /// The left and the right child.
    child: [Option<usize>; 2],
    red: bool,
}

impl Nodes {
    pub(super) fn new(hashes: Vec<i32>) -> Self {
        let links = vec![Link::default(); hashes.len()];
        Self { hashes, links }
    }

    pub(super) fn hash(&self, node: usize) -> i32 {
        self.hashes[node]
    }

    /// The side of `parent` that `node` belongs on: 0 left, 1 right.
    ///
    /// ponytail: equal hashes go left; Java orders them by identity hash code, which no run
    /// repeats.
    fn side(&self, parent: usize, node: usize) -> usize {
        usize::from(self.hashes[node] > self.hashes[parent])
    }

    fn root_of(&self, mut node: usize) -> usize {
        while let Some(parent) = self.links[node].parent {
            node = parent;
        }
        node
    }

    /// `treeify`: builds the tree from the chain and moves its root to the front.
    pub(super) fn treeify(&mut self, chain: &mut Vec<usize>) {
        let mut root = None;
        for &node in chain.iter() {
            self.links[node] = Link::default();
            match root {
                None => root = Some(node),
                Some(top) => {
                    self.attach(top, node);
                    self.balance(node);
                    root = Some(self.root_of(node));
                }
            }
        }
        if let Some(root) = root {
            front(chain, root);
        }
    }

    /// The new entry follows its parent in the chain.
    pub(super) fn put(&mut self, chain: &mut Vec<usize>, node: usize) {
        let Some(&first) = chain.first() else {
            chain.push(node);
            return;
        };
        self.links[node] = Link::default();
        let parent = self.attach(self.root_of(first), node);
        let after = chain
            .iter()
            .position(|&n| n == parent)
            .map_or(chain.len(), |i| i + 1);
        chain.insert(after, node);
        self.balance(node);
        front(chain, self.root_of(node));
    }

    /// Hangs `node` as a leaf under `top`; returns its parent.
    fn attach(&mut self, top: usize, node: usize) -> usize {
        let mut at = top;
        loop {
            let side = self.side(at, node);
            if let Some(child) = self.links[at].child[side] {
                at = child;
            } else {
                self.links[at].child[side] = Some(node);
                self.links[node].parent = Some(at);
                return at;
            }
        }
    }

    /// Restores the balance after an insert.
    fn balance(&mut self, mut x: usize) {
        self.links[x].red = true;
        loop {
            let Some(parent) = self.links[x].parent else {
                self.links[x].red = false;
                return;
            };
            let Some(grand) = self.links[parent].parent else {
                return;
            };
            if !self.links[parent].red {
                return;
            }
            let side = usize::from(self.links[grand].child[1] == Some(parent));
            if let Some(uncle) = self.links[grand].child[1 - side]
                && self.links[uncle].red
            {
                self.links[uncle].red = false;
                self.links[parent].red = false;
                self.links[grand].red = true;
                x = grand;
                continue;
            }
            let mut top = parent;
            if self.links[parent].child[1 - side] == Some(x) {
                self.rotate(parent, side);
                top = x;
                x = parent;
            }
            self.links[top].red = false;
            self.links[grand].red = true;
            self.rotate(grand, 1 - side);
        }
    }

    /// Rotates `node` down towards `side`, lifting its other child.
    fn rotate(&mut self, node: usize, side: usize) {
        let Some(up) = self.links[node].child[1 - side] else {
            return;
        };
        let inner = self.links[up].child[side];
        self.links[node].child[1 - side] = inner;
        if let Some(inner) = inner {
            self.links[inner].parent = Some(node);
        }
        let parent = self.links[node].parent;
        self.links[up].parent = parent;
        if let Some(parent) = parent {
            let at = usize::from(self.links[parent].child[1] == Some(node));
            self.links[parent].child[at] = Some(up);
        }
        self.links[up].child[side] = Some(node);
        self.links[node].parent = Some(up);
    }
}

/// Moves the root of the tree to the front of its chain.
fn front(chain: &mut Vec<usize>, root: usize) {
    if let Some(at) = chain.iter().position(|&n| n == root) {
        let node = chain.remove(at);
        chain.insert(0, node);
    }
}
