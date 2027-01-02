//! Which block states of a world a plugin holds, by hook. The table is made again when the
//! plugins that claim blocks change.

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::behaviour::{Falls, Pos};
use orewyn_shared::world::packed;

use orewyn_contracts::{BlockHook, ItemClaim, PluginId};

use crate::kernel::chunks::WorldChunks;
use crate::kernel::slot::PluginSlot;

use super::HeldNote;
use super::douse::Douse;
use super::steps::Step;
use super::weather::WeatherColumn;

mod items;

/// The plugin that holds each hook of a state, as its number, or 0.
type Owners = [u16; BlockHook::COUNT];

/// A state whose hooks nobody claims.
const NONE: Owners = [0; BlockHook::COUNT];

/// A plugin that claims blocks or items, as the tables were made from it.
#[derive(Debug)]
struct Claimant {
    id: PluginId,
    blocks: BTreeMap<String, BTreeSet<BlockHook>>,
    items: BTreeMap<String, ItemClaim>,
    crafting: BTreeSet<String>,
    weather: bool,
}

impl Claimant {
    fn new(slot: &PluginSlot) -> Self {
        Self {
            id: slot.manifest.id.clone(),
            blocks: slot.manifest.blocks.clone(),
            items: slot.manifest.items.clone(),
            crafting: slot.manifest.crafting.clone(),
            weather: slot.manifest.weather_ticks,
        }
    }

    fn is(&self, slot: &PluginSlot) -> bool {
        self.id == slot.manifest.id
            && self.blocks == slot.manifest.blocks
            && self.items == slot.manifest.items
            && self.crafting == slot.manifest.crafting
            && self.weather == slot.manifest.weather_ticks
    }
}

/// The plugins that claim blocks, and what each has read of the worlds.
#[derive(Default)]
pub(crate) struct Claims {
    claimants: Vec<Claimant>,
    /// Rises when the claimants change, so that each world makes its table again.
    stamp: u64,
    pub(super) held: BTreeMap<(PluginId, String), super::level::Held>,
}

impl Claims {
    /// Takes the claimants from the running plugins.
    pub(crate) fn update<'a>(&mut self, slots: &(impl Iterator<Item = &'a PluginSlot> + Clone)) {
        let now = || slots.clone().filter(|s| s.manifest.claims());
        // The stamp stays while the claims do, so a reload of another plugin drops no start.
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

    /// Whether a plugin claims `compost` of the composter.
    pub(crate) fn composters(&self) -> bool {
        let composts = |c: &Claimant| {
            let hooks = c.blocks.get("minecraft:composter");
            hooks.is_some_and(|h| h.contains(&BlockHook::Compost))
        };
        self.claimants.iter().any(composts)
    }

    pub(crate) fn id(&self, owner: u16) -> Option<&PluginId> {
        let at = usize::from(owner).checked_sub(1)?;
        self.claimants.get(at).map(|c| &c.id)
    }

    /// The number of the plugin in the tables, if it claims.
    pub(crate) fn number(&self, id: &PluginId) -> Option<u16> {
        let at = self.claimants.iter().position(|c| c.id == *id)?;
        u16::try_from(at + 1).ok()
    }

    /// Makes the table of a world again, if the claimants changed since it was made.
    pub(crate) fn apply(&self, chunks: &mut WorldChunks) {
        if chunks.ticks.claimed.stamp == self.stamp {
            return;
        }
        let mine: Vec<(u16, &Claimant)> = (1..).zip(&self.claimants).collect();
        let owner = owners(chunks, &mine);
        let native = &chunks.ticks.randomly;
        let random = BlockHook::RandomTick as usize;
        let claimed = |s: usize| owner.get(s).and_then(|o| o.get(random)) != Some(&0);
        let active = (0..owner.len())
            .map(|s| claimed(s) || native.get(s) == Some(&true))
            .collect();
        let tick = BlockHook::BlockEntityTick as usize;
        let entities = owner.iter().any(|o| o.get(tick).is_some_and(|&o| o != 0));
        let weather = mine.iter().find(|(_, c)| c.weather).map(|&(n, _)| n);
        // The ends of holds name their plugin, so they outlive the table.
        let holds = std::mem::take(&mut chunks.ticks.claimed.holds);
        chunks.ticks.claimed = Claimed {
            entities,
            stamp: self.stamp,
            owner,
            active,
            starts: Vec::new(),
            steps: Vec::new(),
            douses: Vec::new(),
            holds,
            weather,
            columns: Vec::new(),
        };
    }
}

/// By state ID, the plugins that hold its hooks; empty when no state is claimed.
fn owners(chunks: &WorldChunks, claimants: &[(u16, &Claimant)]) -> Vec<Owners> {
    let Some(registry) = chunks.registry() else {
        return Vec::new();
    };
    for (_, c) in claimants {
        for (block, hooks) in &c.blocks {
            // Carts and boats are no blocks, and only the loot hook takes them.
            let vehicle = block.ends_with("_minecart") || block.contains("_chest_");
            let only_loot = hooks.iter().all(|h| *h == BlockHook::Loot);
            if !(registry.block_names().contains(block) || (vehicle && only_loot)) {
                tracing::warn!(plugin.id = %c.id, "the plugin claims `{block}`, which is no block");
            }
        }
    }
    let count = u32::try_from(registry.state_count()).unwrap_or(u32::MAX);
    let all: Vec<Owners> = (0..count)
        .map(|state| {
            let mut owners = NONE;
            let name = registry.block_name(state);
            for (number, c) in claimants {
                for &hook in name.and_then(|n| c.blocks.get(n)).into_iter().flatten() {
                    if let Some(o) = owners.get_mut(hook as usize) {
                        *o = *number;
                    }
                }
            }
            owners
        })
        .collect();
    if all.iter().all(|o| *o == NONE) {
        return Vec::new();
    }
    all
}

/// One thing that happened to a claimed block and waits for its plugin.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Start {
    pub(crate) owner: u16,
    pub(crate) hook: BlockHook,
    pub(crate) at: u64,
    /// The second word of the hooks that have one.
    pub(crate) data: Option<u64>,
}

impl Claimed {
    /// Whether a plugin claims a block of this world.
    pub(super) fn any(&self) -> bool {
        !self.owner.is_empty()
    }
}

/// The claims of one world.
#[derive(Debug, Default)]
pub(crate) struct Claimed {
    stamp: u64,
    /// By state ID, the plugins that hold its hooks; empty when no state is claimed.
    owner: Vec<Owners>,
    /// By state ID, whether random ticks reach it, natively or by a claim; empty when no
    /// state is claimed.
    pub(crate) active: Vec<bool>,
    /// Whether a plugin claims the block entity tick of any state.
    pub(super) entities: bool,
    /// What waits for the plugins, in the order it happened.
    pub(super) starts: Vec<Start>,
    /// The players and mobs on claimed blocks that wait for the plugins, in that order.
    pub(super) steps: Vec<Step>,
    /// The burning bodies that claimed blocks put out, in that order.
    pub(super) douses: Vec<Douse>,
    /// The steps and ends of held uses that wait for the plugins.
    pub(super) holds: Vec<HeldNote>,
    /// The plugin that holds the weather ticks.
    weather: Option<u16>,
    /// The columns of weather ticks that wait for it, in the order of the picks.
    pub(super) columns: Vec<WeatherColumn>,
}

impl Claimed {
    /// Whether a plugin holds the weather ticks, so that the core runs none.
    pub(crate) fn weather(&self) -> bool {
        self.weather.is_some()
    }

    /// The plugin that holds the weather ticks.
    pub(super) fn weather_owner(&self) -> Option<u16> {
        self.weather
    }

    /// Notes a column for the plugin that holds the weather ticks.
    pub(crate) fn note_column(&mut self, [x, y, z]: Pos, falls: Falls) {
        let at = packed::block([x, y, z].into());
        self.columns.push(WeatherColumn { at, falls });
    }

    /// Another number after the claims changed.
    pub(crate) fn stamp(&self) -> u64 {
        self.stamp
    }

    /// The number of the plugin that holds a hook of a state.
    pub(crate) fn owner(&self, state: u32, hook: BlockHook) -> Option<u16> {
        let owners = self.owner.get(state as usize)?;
        owners.get(hook as usize).copied().filter(|&o| o != 0)
    }

    /// Notes that a hook of the block of `state` at `pos` is due, if a plugin claims it.
    pub(crate) fn note(
        &mut self,
        state: u32,
        hook: BlockHook,
        pos: Pos,
        data: Option<u64>,
    ) -> bool {
        let Some(owner) = self.owner(state, hook) else {
            return false;
        };
        let at = packed::block(pos.into());
        self.starts.push(Start {
            owner,
            hook,
            at,
            data,
        });
        true
    }
}
