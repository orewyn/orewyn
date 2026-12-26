//! Which block states of a world a plugin holds. The table is made again when the plugins
//! that claim blocks change.

use std::collections::BTreeSet;

use crate::plugin::{BlockHook, PluginId};

use crate::kernel::chunks::WorldChunks;
use crate::kernel::slot::PluginSlot;

/// A plugin that claims blocks, as the tables were made from it.
#[derive(Debug)]
struct Claimant {
    id: PluginId,
    /// The blocks whose random ticks it claims.
    random: BTreeSet<String>,
    select: crate::plugin::WorldSelect,
}

/// Whether the slot runs a plugin that claims blocks. A plugin that claims runs once for the
/// instance.
fn claims(slot: &PluginSlot) -> bool {
    slot.on && slot.world.is_none() && !slot.manifest.blocks.is_empty()
}

/// The blocks whose random ticks a slot claims.
fn random(slot: &PluginSlot) -> impl Iterator<Item = &String> {
    let blocks = slot.manifest.blocks.iter();
    blocks
        .filter(|(_, hooks)| hooks.contains(&BlockHook::RandomTick))
        .map(|(block, _)| block)
}

impl Claimant {
    fn new(slot: &PluginSlot) -> Self {
        Self {
            id: slot.manifest.id.clone(),
            random: random(slot).cloned().collect(),
            select: slot.select.clone(),
        }
    }

    fn is(&self, slot: &PluginSlot) -> bool {
        self.id == slot.manifest.id
            && self.select == slot.select
            && self.random.iter().eq(random(slot))
    }
}

/// The plugins that claim blocks, and what each has read of the worlds.
#[derive(Default)]
pub(crate) struct Claims {
    claimants: Vec<Claimant>,
    /// Rises when the claimants change, so that each world makes its table again.
    stamp: u64,
    pub(super) held: std::collections::BTreeMap<(PluginId, String), super::level::Held>,
}

impl Claims {
    /// Takes the claimants from the running plugins.
    pub(crate) fn update(&mut self, slots: &[PluginSlot]) {
        let now = || slots.iter().filter(|s| claims(s));
        // Asked in every tick, so without a copy of anything while nothing changed.
        let same = now().count() == self.claimants.len()
            && self.claimants.iter().zip(now()).all(|(c, s)| c.is(s));
        if same {
            return;
        }
        self.claimants = now().map(Claimant::new).collect();
        self.stamp = self.stamp.wrapping_add(1);
        let claims = &self.claimants;
        self.held
            .retain(|(id, _), _| claims.iter().any(|c| c.id == *id));
    }

    pub(super) fn id(&self, owner: u16) -> Option<&PluginId> {
        let at = usize::from(owner).checked_sub(1)?;
        self.claimants.get(at).map(|c| &c.id)
    }

    /// Makes the table of a world again, if the claimants changed since it was made.
    pub(crate) fn apply(&self, world: &str, chunks: &mut WorldChunks) {
        if chunks.ticks.claimed.stamp == self.stamp {
            return;
        }
        let sees = |c: &&Claimant| c.select.selects(world);
        let mine: Vec<(u16, &Claimant)> = (1..)
            .zip(&self.claimants)
            .filter(|(_, c)| sees(c))
            .collect();
        let owner = owners(chunks, &mine);
        let native = &chunks.ticks.randomly;
        let any = owner.iter().any(|&o| o != 0);
        let active = if any {
            (0..owner.len())
                .map(|s| owner.get(s) != Some(&0) || native.get(s) == Some(&true))
                .collect()
        } else {
            Vec::new()
        };
        chunks.ticks.claimed = Claimed {
            stamp: self.stamp,
            owner: if any { owner } else { Vec::new() },
            active,
            picked: Vec::new(),
        };
    }
}

/// By state ID, the number of the plugin that holds the random ticks, or 0.
fn owners(chunks: &WorldChunks, claimants: &[(u16, &Claimant)]) -> Vec<u16> {
    let Some(registry) = chunks.registry() else {
        return Vec::new();
    };
    for (_, c) in claimants {
        for block in &c.random {
            if !registry.block_names().contains(block) {
                tracing::warn!(plugin.id = %c.id, "the plugin claims `{block}`, which is no block");
            }
        }
    }
    let count = u32::try_from(registry.state_count()).unwrap_or(u32::MAX);
    (0..count)
        .map(|state| {
            let name = registry.block_name(state);
            let holds = |(_, c): &&(u16, &Claimant)| name.is_some_and(|n| c.random.contains(n));
            claimants.iter().find(holds).map_or(0, |(n, _)| *n)
        })
        .collect()
}

/// The claims of one world.
#[derive(Debug, Default)]
pub(crate) struct Claimed {
    stamp: u64,
    /// By state ID, the number of the plugin that holds its random ticks, or 0; empty when no
    /// state is claimed.
    pub(crate) owner: Vec<u16>,
    /// By state ID, whether random ticks reach it, natively or by a claim; empty when no
    /// state is claimed.
    pub(crate) active: Vec<bool>,
    /// The claimed blocks that random ticks picked in this tick: the plugin's number and the
    /// packed position, in the order of the picks.
    pub(crate) picked: Vec<(u16, u64)>,
}
