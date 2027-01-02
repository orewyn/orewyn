//! What one tick tells each client.

use std::collections::BTreeMap;

use crate::model::{EquipmentSlot, Tracked};

use super::scene::{Player, Scene};
use crate::kernel::entity_tracking::{Report, Tracker, Watcher};
use crate::kernel::store::EntityId;

/// What one client is told this tick. What leaves view goes first: an entity that a client
/// loses in one world may appear to it again in the same tick.
#[derive(Default)]
struct Lists {
    first: Vec<Tracked>,
    then: Vec<Tracked>,
}

impl Lists {
    fn joined(mut self) -> Vec<Tracked> {
        if self.first.is_empty() {
            return self.then;
        }
        self.first.append(&mut self.then);
        self.first
    }
}

/// The numbers of the watchers of one world, by their places in what its tracker was given.
pub(super) struct Numbers(Vec<Option<usize>>);

impl Numbers {
    pub(super) fn at(&self, place: u32) -> Option<usize> {
        usize::try_from(place)
            .ok()
            .and_then(|p| self.0.get(p).copied().flatten())
    }
}

/// What each client is told this tick. Each player of the tick has a number, which finds its
/// lists without a search: the pairs of an entity and a viewer grow with the square of the
/// players in one place.
pub(super) struct Outbox {
    /// The players of the tick, in entity order. The number of one is its place here.
    clients: Vec<EntityId>,
    /// The lists of each of `clients`, by number.
    lists: Vec<Lists>,
    /// The lists of those who are no player of this tick, such as one who just left.
    others: BTreeMap<EntityId, Lists>,
}

impl Outbox {
    /// `players` are in entity order.
    pub(super) fn new(players: &[Player]) -> Self {
        Self {
            clients: players.iter().map(|p| p.entity).collect(),
            lists: players.iter().map(|_| Lists::default()).collect(),
            others: BTreeMap::new(),
        }
    }

    /// The number of `client` for this tick, if it is one of the players.
    fn number(&self, client: EntityId) -> Option<usize> {
        self.clients.binary_search(&client).ok()
    }

    /// The numbers of the `watchers` of one world, whose lists get room for the updates of
    /// `report`, so that none of them grows while the viewers are told.
    pub(super) fn numbered(&mut self, watchers: &[Watcher], report: &Report) -> Numbers {
        let numbers: Vec<_> = watchers.iter().map(|w| self.number(w.id)).collect();
        let mut updates = vec![0_usize; watchers.len()];
        for entry in report.entries().iter().filter(|e| e.update.is_some()) {
            for &place in report.places(entry) {
                if let Some(n) = usize::try_from(place).ok().and_then(|p| updates.get_mut(p)) {
                    *n += 1;
                }
            }
        }
        for (number, more) in numbers.iter().zip(updates) {
            if let Some(lists) = number.and_then(|n| self.lists.get_mut(n)) {
                lists.then.reserve(more);
            }
        }
        Numbers(numbers)
    }

    pub(super) fn first(&mut self, client: EntityId) -> &mut Vec<Tracked> {
        &mut self.lists(client).first
    }

    pub(super) fn then(&mut self, client: EntityId, what: Tracked) {
        self.lists(client).then.push(what);
    }

    /// [`Self::then`], for a caller that has the [`Self::number`] of the client.
    pub(super) fn then_numbered(&mut self, number: Option<usize>, client: EntityId, what: Tracked) {
        match number.and_then(|n| self.lists.get_mut(n)) {
            Some(lists) => lists.then.push(what),
            None => self.then(client, what),
        }
    }

    fn lists(&mut self, client: EntityId) -> &mut Lists {
        let number = self.number(client);
        match number.and_then(|n| self.lists.get_mut(n)) {
            Some(lists) => lists,
            None => self.others.entry(client).or_default(),
        }
    }

    /// What `client` is told after what leaves its view, if anything.
    fn told(&mut self, client: EntityId) -> Option<&mut Vec<Tracked>> {
        let number = self.number(client);
        let lists = match number {
            Some(n) => self.lists.get_mut(n),
            None => self.others.get_mut(&client),
        };
        lists.map(|l| &mut l.then)
    }

    /// Whether `client` is told this tick that `id` came into view.
    pub(super) fn spawns(&self, client: EntityId, id: EntityId) -> bool {
        let lists = self.number(client).and_then(|n| self.lists.get(n));
        let lists = lists.or_else(|| self.others.get(&client));
        let mut then = lists.into_iter().flat_map(|l| &l.then);
        then.any(|t| matches!(t, Tracked::Spawn(s) if s.id == id.0))
    }

    /// Takes the slots that are `taken` out of what `client` is told that `id` holds and wears.
    pub(super) fn withhold(
        &mut self,
        client: EntityId,
        id: EntityId,
        taken: impl Fn(EquipmentSlot) -> bool,
    ) {
        let Some(then) = self.told(client) else {
            return;
        };
        then.retain_mut(|t| match t {
            Tracked::Equipment { id: of, slots } if *of == id.0 => {
                slots.retain(|&(slot, _)| !taken(slot));
                !slots.is_empty()
            }
            _ => true,
        });
    }

    /// Tells each viewer of `id` what `what` makes, if `id` is in `scene`.
    pub(super) fn watched(
        &mut self,
        scene: &Scene,
        tracker: &Tracker,
        id: EntityId,
        what: impl Fn() -> Tracked,
    ) {
        if scene.sources.contains_key(&id) {
            for &client in tracker.watchers(id) {
                self.then(client, what());
            }
        }
    }

    /// What each client is told, in entity order.
    pub(super) fn into_commands(self) -> BTreeMap<EntityId, Vec<Tracked>> {
        let mut all = self.others;
        all.extend(self.clients.into_iter().zip(self.lists));
        all.into_iter()
            .map(|(client, lists)| (client, lists.joined()))
            .filter(|(_, told)| !told.is_empty())
            .collect()
    }
}
