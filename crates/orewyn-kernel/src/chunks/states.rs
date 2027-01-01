//! What the kernel asks of a block with every change and tick: who answers for its state and
//! what the state is. A world finds this once for each state and reads it by the state ID,
//! so none of it compares a name.

use std::sync::Arc;

use orewyn_shared::world::BlockRegistry;
use orewyn_shared::world::behaviour::{BlockBehaviour, Traits};
use orewyn_shared::world::poi::{PoiType, poi_of_state};

use super::world::WorldChunks;
use crate::kernel::inventory::{Kind, container::Container};

/// Whether an update does anything to a state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Updates {
    Answered,
    /// [`BlockBehaviour::is_inert`], or no provider claims it.
    Passed,
}

/// The facts of a block state. Most states of a world share theirs with others.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Facts {
    /// The place of the first provider that claims the block.
    pub(super) provider: Option<u16>,
    /// What that provider knows about the state.
    pub(super) traits: Option<Traits>,
    /// Water itself, not a block that holds water.
    pub(super) water: bool,
    /// Is or holds water.
    pub(super) holds_water: bool,
    /// From the state to the one without its water.
    pub(super) dry: i32,
    pub(super) updates: Updates,
    pub(super) container: Option<Container>,
    /// Whether the block holds items that comparators count.
    pub(super) holds_items: bool,
    /// The point of interest that a block of the state is.
    pub(super) poi: Option<&'static PoiType>,
}

/// The facts of each state. Two bytes for each state, since every world has its own.
#[derive(Debug, Default)]
pub(super) struct States {
    /// By state ID, the place in `facts`.
    index: Vec<u16>,
    facts: Vec<Facts>,
    /// The state ID of a water source.
    water: Option<u32>,
}

impl States {
    fn read(registry: &BlockRegistry, providers: &[Arc<dyn BlockBehaviour>]) -> Self {
        let claimed: Vec<Option<u16>> = registry
            .block_names()
            .iter()
            .map(|name| providers.iter().position(|p| p.claims(name)))
            .map(|at| at.and_then(|at| u16::try_from(at).ok()))
            .collect();
        let mut states = Self {
            water: registry.state_id("minecraft:water", &[]),
            ..Self::default()
        };
        for state in (0..).take(registry.state_count()) {
            let block = registry.state(state).map(|s| s.block);
            let provider = block.and_then(|b| claimed.get(b as usize).copied()?);
            let name = registry.block_name(state);
            let behaviour = provider.and_then(|at| providers.get(usize::from(at)));
            let waterlogged = registry
                .state(state)
                .is_some_and(|s| s.pairs().any(|p| p == ("waterlogged", "true")));
            let dried = if waterlogged {
                registry.dried(state)
            } else {
                state
            };
            states.push(Facts {
                provider,
                traits: behaviour.map(|b| b.traits(state)),
                water: name == Some("minecraft:water"),
                holds_water: behaviour
                    .and_then(|b| b.fluid_of(state))
                    .is_some_and(|fluid| fluid.ends_with("water")),
                dry: dried.wrapping_sub(state).cast_signed(),
                updates: if behaviour.is_none_or(|b| b.is_inert(state)) {
                    Updates::Passed
                } else {
                    Updates::Answered
                },
                container: Container::of(registry, state),
                holds_items: name.and_then(Kind::of).and_then(Kind::entity).is_some(),
                poi: poi_of_state(registry, state),
            });
        }
        states
    }

    /// Adds the facts of the next state.
    fn push(&mut self, facts: Facts) {
        // The states of a block follow each other, so the last facts found are the likely ones.
        let found = self.facts.iter().rposition(|f| *f == facts);
        let at = found.unwrap_or_else(|| {
            self.facts.push(facts);
            self.facts.len() - 1
        });
        // There are fewer states, so fewer facts, than a `u16` counts.
        self.index.push(u16::try_from(at).unwrap_or(u16::MAX));
    }

    pub(super) fn get(&self, state: u32) -> Option<&Facts> {
        let at = *self.index.get(state as usize)?;
        self.facts.get(usize::from(at))
    }

    pub(super) fn water(&self) -> Option<u32> {
        self.water
    }
}

impl WorldChunks {
    /// Whether no update does anything to a state.
    pub(crate) fn is_inert(&self, state: u32) -> bool {
        let facts = self.states.get(state);
        facts.is_some_and(|f| f.updates == Updates::Passed)
    }

    /// Whether a block of the state holds items that comparators count.
    pub(crate) fn holds_items(&self, state: u32) -> bool {
        self.states.get(state).is_some_and(|s| s.holds_items)
    }

    /// Reads the facts of every state from the registry and the providers: when the world is
    /// made, and when a reload replaces providers.
    pub(crate) fn find_states(&mut self) {
        self.states = self
            .registry()
            .map(|registry| States::read(registry, &self.providers.blocks))
            .unwrap_or_default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_with_the_same_facts_share_them() {
        let facts = |water| Facts {
            provider: None,
            traits: None,
            water,
            holds_water: water,
            dry: 0,
            updates: Updates::Answered,
            container: None,
            holds_items: false,
            poi: None,
        };
        let mut states = States::default();
        for water in [false, true, true, false] {
            states.push(facts(water));
        }
        assert_eq!(states.facts.len(), 2);
        assert_eq!(states.get(3), Some(&facts(false)));
        assert_eq!(states.get(4), None);
    }
}
