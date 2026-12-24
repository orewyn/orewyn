//! The replay of vanilla's decoration order
//! ([ADR 0310](../../../../../docs/adr/0310-parity-replays-vanillas-decoration-order.md)): the chunks
//! of one recording are decorated in the order in which the vanilla server decorated them, and
//! each target is compared once nothing can write into it any more.

use std::collections::{BTreeMap, BTreeSet};

use orewyn::vanilla::worldgen::features::FeatureWorld;

pub type Pos = (i32, i32);

/// A chunk position of a manifest.
pub fn pair(value: &serde_json::Value) -> Pos {
    let at = |i: usize| i32::try_from(value[i].as_i64().unwrap()).unwrap();
    (at(0), at(1))
}

/// The chunks of `dimension` in the order in which vanilla decorated them.
pub fn order(file: &str, dimension: &str) -> Vec<Pos> {
    file.lines()
        .filter_map(|line| {
            let mut words = line.split(' ');
            (words.next()? == dimension).then(|| {
                let mut number = || words.next().unwrap().parse().unwrap();
                (number(), number())
            })
        })
        .collect()
}

/// A chunk and the eight around it, which its decoration reads and writes.
fn around((x, z): Pos) -> impl Iterator<Item = Pos> {
    (-1..=1).flat_map(move |dz| (-1..=1).map(move |dx| (x + dx, z + dz)))
}

/// What the replay of a set of targets has to do.
pub struct Plan {
    /// The decorations that can change a target, in vanilla's order.
    steps: Vec<Pos>,
    /// The targets that are final after each step.
    ready: BTreeMap<usize, Vec<Pos>>,
    /// The chunks that no later step touches, by step.
    done: BTreeMap<usize, Vec<Pos>>,
}

impl Plan {
    /// # Panics
    /// When a chunk next to a target is not in the order: vanilla made the target `full`, so it
    /// decorated all nine.
    pub fn new(order: &[Pos], targets: &[Pos]) -> Self {
        let known: BTreeSet<Pos> = order.iter().copied().collect();
        for &target in targets {
            for pos in around(target) {
                assert!(
                    known.contains(&pos),
                    "chunk {pos:?} next to the target {target:?} is not in the recorded order"
                );
            }
        }
        // Backwards: a decoration matters when it touches a chunk that a later one, or a
        // target, depends on.
        let mut touched: BTreeSet<Pos> = targets.iter().copied().collect();
        let mut steps: Vec<Pos> = Vec::new();
        for &pos in order.iter().rev() {
            if around(pos).any(|p| touched.contains(&p)) {
                touched.extend(around(pos));
                steps.push(pos);
            }
        }
        steps.reverse();
        let mut last: BTreeMap<Pos, usize> = BTreeMap::new();
        for (i, &step) in steps.iter().enumerate() {
            for pos in around(step) {
                last.insert(pos, i);
            }
        }
        let mut ready: BTreeMap<usize, Vec<Pos>> = BTreeMap::new();
        for &target in targets {
            ready.entry(last[&target]).or_default().push(target);
        }
        // Promoting a target reads the chunks around it, so they stay until it is compared.
        for (&i, chunks) in &ready {
            for &target in chunks {
                for pos in around(target) {
                    let kept = last.entry(pos).or_insert(i);
                    *kept = (*kept).max(i);
                }
            }
        }
        let mut done: BTreeMap<usize, Vec<Pos>> = BTreeMap::new();
        for (pos, i) in last {
            done.entry(i).or_default().push(pos);
        }
        Self { steps, ready, done }
    }

    /// Decorates the steps in `world` and calls `compare` for each target once it is final.
    pub fn run(&self, world: &mut FeatureWorld, mut compare: impl FnMut(&FeatureWorld, Pos)) {
        let mut spent: BTreeSet<Pos> = BTreeSet::new();
        for (i, &(x, z)) in self.steps.iter().enumerate() {
            world.decorate_chunk(x, z).unwrap();
            for &target in self.ready.get(&i).into_iter().flatten() {
                // The server made the chunk full, so it updated the marked blocks.
                world.promote(target);
                compare(world, target);
            }
            // Dropping walks every chunk of the world, so it waits for a batch.
            spent.extend(self.done.get(&i).into_iter().flatten());
            if spent.len() >= 64 {
                world.retain(|p| !spent.contains(&p));
                spent.clear();
            }
        }
    }
}

#[test]
fn a_plan_keeps_the_neighbours_of_a_target_until_it_is_compared() {
    let order: Vec<Pos> = (-2..=2)
        .flat_map(|x| (-1..=1).map(move |z| (x, z)))
        .collect();
    let plan = Plan::new(&order, &[(0, 0)]);
    let ready = *plan.ready.keys().next().unwrap();
    for pos in around((0, 0)) {
        let dropped = plan.done.iter().find(|(_, c)| c.contains(&pos));
        assert!(dropped.is_some_and(|(&i, _)| i >= ready), "{pos:?}");
    }
}

#[test]
fn a_plan_keeps_only_the_decorations_a_target_depends_on() {
    let order: Vec<Pos> = (-1..=1)
        .flat_map(|x| (-1..=1).map(move |z| (x, z)))
        .chain([(40, 40), (3, 0), (0, 3)])
        .collect();
    let plan = Plan::new(&order, &[(0, 0)]);
    assert_eq!(plan.steps.len(), 9, "later decorations write nowhere near");
    assert_eq!(plan.ready[&8], [(0, 0)]);
}
