//! What two counts differ by, as flows.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::census::{Census, Owner};
use super::{Cause, Holder, Item, ItemFlow};
use crate::model::item::ItemData;

/// Items of one kind that went from one owner to another, were made or were destroyed.
#[derive(Debug)]
pub(super) struct Flow {
    pub world: String,
    pub at: [f64; 3],
    item: Item,
    count: u32,
    from: Option<Holder>,
    to: Option<Holder>,
    cause: Cause,
}

/// One side of a change.
#[derive(Clone)]
struct Side<'a> {
    holder: &'a Holder,
    owner: &'a Owner,
    count: u32,
    cause: Option<Cause>,
}

#[derive(Default)]
struct Change<'a> {
    lost: Vec<Side<'a>>,
    gained: Vec<Side<'a>>,
}

impl Flow {
    fn new(item: &Item, count: u32, from: Option<&Side>, to: Option<&Side>, cause: Cause) -> Self {
        let at = to.or(from).map(|s| (s.owner.world.clone(), s.owner.at));
        let (world, at) = at.unwrap_or_default();
        Self {
            world,
            at,
            item: item.clone(),
            count,
            from: from.map(|s| s.holder.clone()),
            to: to.map(|s| s.holder.clone()),
            cause,
        }
    }

    /// `count` of these items, for another cause.
    fn part(&self, count: u32, cause: Cause) -> Self {
        Self {
            world: self.world.clone(),
            at: self.at,
            item: self.item.clone(),
            count,
            from: self.from.clone(),
            to: self.to.clone(),
            cause,
        }
    }

    /// The bytes that the SDK reads: the cause, the count, the hash of the components, the
    /// two owners, then the item ID.
    pub(super) fn payload(&self) -> Vec<u8> {
        let mut out = vec![self.cause as u8];
        out.extend(self.count.to_le_bytes());
        out.extend(self.item.1.to_le_bytes());
        for holder in [&self.from, &self.to] {
            match holder {
                None => out.push(0),
                Some(Holder::Player(uuid)) => {
                    out.push(1);
                    out.extend(uuid.as_bytes());
                }
                Some(Holder::Entity(uuid)) => {
                    out.push(2);
                    out.extend(uuid.as_bytes());
                }
                Some(Holder::Block(_, pos)) => {
                    out.push(3);
                    out.extend(pos.iter().flat_map(|c| c.to_le_bytes()));
                }
            }
        }
        out.extend(self.item.0.as_bytes());
        out
    }
}

/// The changes by item, in the order of the items and then of the owners.
fn changes<'a>(
    last: &'a Census,
    now: &'a Census,
    flow: &ItemFlow,
) -> BTreeMap<&'a Item, Change<'a>> {
    let mut changes: BTreeMap<&Item, Change> = BTreeMap::new();
    for (holder, owner) in &now.owners {
        let was = last.owners.get(holder);
        for (item, &n) in &owner.items {
            let had = was.and_then(|o| o.items.get(item)).copied().unwrap_or(0);
            if n > had {
                let came = !last.covers(holder, &owner.world, owner.at);
                let cause = came.then_some(Cause::Loaded);
                changes.entry(item).or_default().gained.push(Side {
                    holder,
                    owner,
                    count: n - had,
                    cause: cause.or_else(|| flow.cause(holder, &item.0)),
                });
            }
        }
    }
    for (holder, owner) in &last.owners {
        let is = now.owners.get(holder);
        for (item, &had) in &owner.items {
            let n = is.and_then(|o| o.items.get(item)).copied().unwrap_or(0);
            if had > n {
                let left = !now.covers(holder, &owner.world, owner.at);
                let cause = left.then_some(Cause::Unloaded);
                changes.entry(item).or_default().lost.push(Side {
                    holder,
                    owner,
                    count: had - n,
                    cause: cause.or_else(|| flow.cause(holder, &item.0)),
                });
            }
        }
    }
    changes
}

/// The cause of a move from one owner to another.
fn moved(from: &Side, to: &Side) -> Cause {
    let dead = [from.cause, to.cause].contains(&Some(Cause::Death));
    match (from.holder, to.holder) {
        _ if dead => Cause::Death,
        (Holder::Entity(_), Holder::Player(_)) => Cause::PickedUp,
        (Holder::Player(_), Holder::Entity(_)) => Cause::Dropped,
        _ => Cause::Moved,
    }
}

/// Whether a change can be one end of a move.
fn pairs(side: &Side) -> bool {
    side.cause.is_none_or(Cause::moves)
}

impl Change<'_> {
    /// Takes what a loss matches a gain of another owner out of both, as moves.
    fn pair(&mut self, item: &Item, flows: &mut Vec<Flow>) {
        for to in self.gained.iter_mut().filter(|s| pairs(s)) {
            // An owner in the same world first.
            for same_world in [true, false] {
                let from = self
                    .lost
                    .iter_mut()
                    .filter(|s| pairs(s) && (s.owner.world == to.owner.world) == same_world);
                for from in from {
                    let n = from.count.min(to.count);
                    if n > 0 {
                        flows.push(Flow::new(item, n, Some(from), Some(to), moved(from, to)));
                        from.count -= n;
                        to.count -= n;
                    }
                }
            }
        }
    }

    /// What no move accounts for was destroyed or made.
    fn unpaired(&self, item: &Item, flows: &mut Vec<Flow>) {
        for from in self.lost.iter().filter(|s| s.count > 0) {
            // Nothing but use takes from a player without saying so: placing a block,
            // eating, shooting.
            let unsaid = match from.holder {
                Holder::Player(_) => Cause::Used,
                Holder::Entity(_) | Holder::Block(..) => Cause::Other,
            };
            let cause = from.cause.unwrap_or(unsaid);
            flows.push(Flow::new(item, from.count, Some(from), None, cause));
        }
        for to in self.gained.iter().filter(|s| s.count > 0) {
            let cause = to.cause.unwrap_or(Cause::Other);
            flows.push(Flow::new(item, to.count, None, Some(to), cause));
        }
    }
}

/// What a loss matches a gain of another owner, and what is left is made or destroyed.
pub(super) fn flows(last: &Census, now: &Census, noted: &ItemFlow, items: &ItemData) -> Vec<Flow> {
    let mut flows = Vec::new();
    for (item, mut change) in changes(last, now, noted) {
        change.pair(item, &mut flows);
        change.unpaired(item, &mut flows);
    }
    name_made(&mut flows, noted, items);
    flows
}

/// Names the gains that are left without a cause: what the game made out of something else,
/// up to as many as it made; what stays of an item that was used up, such as the bucket of a
/// lava bucket; and what only changed its components, such as by an anvil or an enchanting
/// table.
fn name_made(flows: &mut Vec<Flow>, noted: &ItemFlow, items: &ItemData) {
    let mut made = noted.made.clone();
    let mut changed: BTreeMap<(Holder, Arc<str>), u32> = BTreeMap::new();
    let mut stays: BTreeMap<Arc<str>, u32> = BTreeMap::new();
    for flow in flows.iter().filter(|f| f.to.is_none()) {
        if let Some(holder) = &flow.from {
            let key = (holder.clone(), Arc::clone(&flow.item.0));
            *changed.entry(key).or_default() += flow.count;
        }
        let kind = items.table.get(&flow.item.0);
        if let Some(left) = kind.and_then(|k| k.remainder.as_deref()) {
            *stays.entry(Arc::from(left)).or_default() += flow.count;
        }
    }
    // What stays may land with another owner, such as when an inventory is full. A call that
    // already counted it is not counted twice.
    for (item, count) in stays {
        let budget = made.entry(item).or_insert((Cause::Crafted, 0));
        budget.1 = budget.1.max(count);
    }
    let mut left = Vec::new();
    for flow in flows.iter_mut() {
        let (None, Some(holder), Cause::Other) = (&flow.from, &flow.to, flow.cause) else {
            continue;
        };
        let mut unnamed = flow.count;
        let key = (holder.clone(), Arc::clone(&flow.item.0));
        let in_place = changed.get_mut(&key).map(|n| (Cause::Crafted, n));
        let by_game = made.get_mut(&flow.item.0).map(|(c, n)| (*c, n));
        for (cause, budget) in by_game.into_iter().chain(in_place) {
            let n = unnamed.min(*budget);
            if n > 0 {
                *budget -= n;
                unnamed -= n;
                left.push(flow.part(n, cause));
            }
        }
        flow.count = unnamed;
    }
    flows.retain(|f| f.count > 0);
    flows.append(&mut left);
}
