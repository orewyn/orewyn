//! What plugins changed about the tab list. Where two plugins change the same thing, the
//! one that asked last wins, and turning it off shows what is under it again.

use std::collections::{BTreeMap, BTreeSet};

use crate::model::{TabEntry, Text};

use crate::kernel::store::EntityId;
use crate::kernel::worlds::TabChange;

/// The header and footer.
pub(super) type Headers = (Text, Text);

/// Each plugin's value, oldest first.
type Layers<T> = Vec<(String, T)>;

fn set<K: Ord, T>(map: &mut BTreeMap<K, Layers<T>>, key: K, plugin: &str, value: Option<T>) {
    let layers = map.entry(key).or_default();
    layers.retain(|(p, _)| p != plugin);
    layers.extend(value.map(|v| (plugin.to_owned(), v)));
    map.retain(|_, l| !l.is_empty());
}

/// By viewer; `None` is everyone, and a viewer's own value beats everyone's.
#[derive(Debug, Default)]
pub(super) struct Overrides {
    headers: BTreeMap<Option<EntityId>, Layers<Headers>>,
    entries: BTreeMap<(Option<EntityId>, EntityId), Layers<TabEntry>>,
}

impl Overrides {
    pub(super) fn apply(&mut self, plugin: &str, change: TabChange) {
        match change {
            TabChange::Header {
                viewer,
                header,
                footer,
            } => {
                let empty = Text::plain("");
                let value = (header != empty || footer != empty).then_some((header, footer));
                set(&mut self.headers, viewer, plugin, value);
            }
            TabChange::Entry {
                viewer,
                target,
                entry,
            } => {
                let value = (entry != TabEntry::default()).then_some(entry);
                set(&mut self.entries, (viewer, target), plugin, value);
            }
        }
    }

    /// What `viewer` sees above and below the list, if a plugin set it.
    pub(super) fn header(&self, viewer: EntityId) -> Option<&Headers> {
        let of = |key| self.headers.get(&key).and_then(|l| l.last());
        of(Some(viewer)).or_else(|| of(None)).map(|(_, h)| h)
    }

    /// What `viewer` sees of the entry of `target`.
    pub(super) fn entry(&self, viewer: EntityId, target: EntityId) -> TabEntry {
        self.merged(&[None, Some(viewer)], target)
    }

    /// What plugins set for everyone about the entry of `target`.
    pub(super) fn entry_for_everyone(&self, target: EntityId) -> TabEntry {
        self.merged(&[None], target)
    }

    /// The layers of `viewers`, later ones on top.
    fn merged(&self, viewers: &[Option<EntityId>], target: EntityId) -> TabEntry {
        let mut out = TabEntry::default();
        let layers = viewers
            .iter()
            .filter_map(|v| self.entries.get(&(*v, target)));
        for (_, e) in layers.flatten() {
            out.name = e.name.clone().or(out.name);
            out.order = e.order.or(out.order);
            out.listed = e.listed.or(out.listed);
        }
        out
    }

    pub(super) fn drop_plugin(&mut self, plugin: &str) {
        for layers in self.headers.values_mut() {
            layers.retain(|(p, _)| p != plugin);
        }
        for layers in self.entries.values_mut() {
            layers.retain(|(p, _)| p != plugin);
        }
        self.headers.retain(|_, l| !l.is_empty());
        self.entries.retain(|_, l| !l.is_empty());
    }

    /// Forgets what was about or for a player who left.
    pub(super) fn retain_players(&mut self, online: &BTreeSet<EntityId>) {
        let here = |v: &Option<EntityId>| v.is_none_or(|v| online.contains(&v));
        self.headers.retain(|v, _| here(v));
        self.entries
            .retain(|(v, t), _| here(v) && online.contains(t));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(viewer: Option<u64>, order: i32) -> TabChange {
        TabChange::Entry {
            viewer: viewer.map(EntityId),
            target: EntityId(1),
            entry: TabEntry {
                order: Some(order),
                ..TabEntry::default()
            },
        }
    }

    #[test]
    fn the_last_plugin_wins_until_it_stops_and_a_viewer_beats_everyone() {
        let (viewer, target) = (EntityId(2), EntityId(1));
        let mut o = Overrides::default();
        o.apply("a", order(None, 1));
        o.apply("b", order(None, 2));
        assert_eq!(o.entry(viewer, target).order, Some(2));
        o.apply("a", order(Some(2), 3));
        assert_eq!(o.entry(viewer, target).order, Some(3));
        assert_eq!(o.entry(target, target).order, Some(2));
        o.drop_plugin("b");
        assert_eq!(o.entry(target, target).order, Some(1));
        o.retain_players(&BTreeSet::from([target]));
        assert_eq!(o.entry(viewer, target).order, Some(1));
    }
}
