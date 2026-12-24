//! The region map of one world.

use std::collections::{BTreeMap, BTreeSet};

use crate::model::{RegionKey, Section};

use super::components::components;
use super::keys::Keys;
use super::merge::join;
use super::split::{Gap, gap};

/// The rules of the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// Sections under which regions merge; at least 1.
    pub buffer: u32,
    /// Ticks that a gap lasts before its region splits.
    pub split_delay: u64,
}

/// One region: its sections and its gap timer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Region {
    /// The sections, all active.
    pub sections: BTreeSet<Section>,
    /// The tick when the region started to have two or more separate groups.
    pub gap_since: Option<u64>,
}

/// What a tick did to the map, in the order to apply it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// A region had no active section left.
    Closed(RegionKey),
    /// Regions joined; `into` is the lowest key.
    Merged {
        /// The key that stays.
        into: RegionKey,
        /// The keys that ended, lowest first.
        from: Vec<RegionKey>,
    },
    /// A region fell apart after its gap lasted. It keeps the group of its lowest section.
    Split {
        /// The region that was split; it keeps its key.
        from: RegionKey,
        /// The new regions, in the order of their lowest sections.
        into: Vec<(RegionKey, Vec<Section>)>,
    },
    /// A group of sections that no region had became a region.
    Opened(RegionKey),
}

/// The regions of one world.
#[derive(Debug, Default, Clone)]
pub struct WorldMap {
    keys: Keys,
    regions: BTreeMap<RegionKey, Region>,
    owner: BTreeMap<Section, RegionKey>,
}

impl WorldMap {
    /// An empty map.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The regions, by key.
    #[must_use]
    pub const fn regions(&self) -> &BTreeMap<RegionKey, Region> {
        &self.regions
    }

    /// The region that owns a section.
    #[must_use]
    pub fn region_of(&self, section: Section) -> Option<RegionKey> {
        self.owner.get(&section).copied()
    }

    /// Whether no region is open.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.regions.is_empty()
    }

    /// Brings the map to the active sections of `tick`: closes, merges,
    /// splits and opens regions, and returns what happened.
    pub fn update(
        &mut self,
        tick: u64,
        active: &BTreeSet<Section>,
        settings: &Settings,
    ) -> Vec<Change> {
        let groups = components(active, settings.buffer);
        let joined = join(&self.owner, &groups, settings.buffer);
        let mut changes: Vec<Change> = Vec::new();
        let kept: BTreeSet<RegionKey> = joined.iter().flat_map(|j| j.parts.clone()).collect();
        changes.extend(
            self.regions
                .keys()
                .filter(|k| !kept.contains(k))
                .map(|k| Change::Closed(*k)),
        );
        let mut regions: BTreeMap<RegionKey, Region> = BTreeMap::new();
        for j in &joined {
            let sets: Vec<&Vec<Section>> = j.groups.iter().filter_map(|g| groups.get(*g)).collect();
            let since = j
                .parts
                .iter()
                .filter_map(|k| self.regions.get(k).and_then(|r| r.gap_since))
                .min();
            let state = gap(sets.len(), since, tick, settings.split_delay);
            let Some(&root) = j.parts.first() else {
                let key = self.keys.take();
                changes.push(Change::Opened(key));
                regions.insert(key, region(&sets, None));
                continue;
            };
            if j.parts.len() > 1 {
                changes.push(Change::Merged {
                    into: root,
                    from: j.parts.iter().skip(1).copied().collect(),
                });
            }
            if state == Gap::Due {
                let mut rest = sets.iter();
                let kept = rest
                    .next()
                    .map_or_else(Region::default, |s| region(&[s], None));
                regions.insert(root, kept);
                let mut into = Vec::new();
                for s in rest {
                    let key = self.keys.take();
                    into.push((key, (*s).clone()));
                    regions.insert(key, region(&[s], None));
                }
                changes.push(Change::Split { from: root, into });
            } else {
                let since = if let Gap::Open(t) = state {
                    Some(t)
                } else {
                    None
                };
                regions.insert(root, region(&sets, since));
            }
        }
        self.owner = regions
            .iter()
            .flat_map(|(k, r)| r.sections.iter().map(|s| (*s, *k)))
            .collect();
        self.regions = regions;
        changes
    }
}

fn region(sets: &[impl AsRef<[Section]>], gap_since: Option<u64>) -> Region {
    Region {
        sections: sets
            .iter()
            .flat_map(|s| s.as_ref().iter().copied())
            .collect(),
        gap_since,
    }
}
