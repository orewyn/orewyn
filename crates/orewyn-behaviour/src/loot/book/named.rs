//! The predicates and item modifiers that a plugin names, of vanilla or of a data pack, and
//! the predicates, item modifiers and number providers that it writes out
//! ([loot](../../../../docs/design/loot.md)).
//!
//! `ponytail:` the file is parsed for each call. Upgrade path: keep what it was parsed to.

use std::sync::Arc;

use orewyn_shared::world::loot::{AskedLoot, AskedReads, LootStack, Named, Refused};

use super::State;
use super::rolls::{neutral, tool};
use crate::vanilla::loot::compute::{self, Number, Provider, Reads};
use crate::vanilla::loot::condition::{Condition, Predicates};
use crate::vanilla::loot::environment::Attribute;
use crate::vanilla::loot::function::Function;
use crate::vanilla::loot::item::id;
use crate::vanilla::loot::roll::Env;

impl State {
    /// The predicate that `text` names or writes out.
    fn predicate(&self, text: &str) -> Result<Condition, Refused> {
        let parser = Predicates::new(&self.tables.library, &self.tables.data);
        let parsed = match compute::written(text) {
            Some(value) => parser.condition(&value, "predicate"),
            None => parser.named(&id(text), text),
        };
        parsed.map_err(|e| e.to_string())
    }

    /// The item modifier that `text` names or writes out.
    fn modifier(&self, text: &str) -> Result<Function, Refused> {
        let parser = Predicates::new(&self.tables.library, &self.tables.data);
        let parsed = match compute::written(text) {
            Some(value) => parser.function(&value, "item modifier"),
            None => parser.modifier(&id(text), text),
        };
        parsed.map_err(|e| e.to_string())
    }

    /// The provider that `text` names or writes out.
    fn provider<T: Number>(&self, text: &str) -> Result<Provider<T>, Refused> {
        let parser = Predicates::new(&self.tables.library, &self.tables.data);
        let parsed = match compute::written(text) {
            Some(value) => parser.provider(&value, "provider"),
            None => parser.named_provider(&id(text), text),
        };
        parsed.map_err(|e| e.to_string())
    }

    /// [`LootBook::int`](orewyn_shared::world::loot::LootBook::int) and `float`.
    pub(super) fn number<T: Number>(
        &mut self,
        loot: &AskedLoot<'_>,
        reads: AskedReads<'_>,
    ) -> Result<T, Refused> {
        let provider = self.provider::<T>(loot.table)?;
        // A written provider draws from one sequence of the plugin.
        let sequence = match compute::written(loot.table) {
            Some(_) => id("minecraft:compute"),
            None => id(loot.table),
        };
        let environment = Arc::clone(&self.environment);
        let attribute = |a: &Attribute| environment.value(a, reads.environment);
        let reads = Reads {
            holder: reads.holder,
            score: reads.score,
            storage: reads.storage,
            attribute: &attribute,
        };
        self.in_context(loot, &sequence, |tables, context, random| {
            let env = &mut Env {
                data: &tables.data,
                context,
                random,
            };
            provider.get(env, &reads)
        })
        .ok_or_else(|| "the number cannot be computed".to_owned())
    }

    /// [`LootBook::offsets`](orewyn_shared::world::loot::LootBook::offsets).
    pub(super) fn offsets(&self, what: Named, name: &str) -> Result<Vec<[i32; 3]>, Refused> {
        let mut out = Vec::new();
        match what {
            Named::Predicate => self.predicate(name)?.offsets(&mut out),
            Named::Modifier => self.modifier(name)?.offsets(&mut out),
            Named::IntProvider => self.provider::<i32>(name)?.offsets(&mut out),
            Named::FloatProvider => self.provider::<f32>(name)?.offsets(&mut out),
        }
        out.sort_unstable();
        out.dedup();
        Ok(out)
    }

    /// [`LootBook::test`](orewyn_shared::world::loot::LootBook::test).
    pub(super) fn test(&mut self, loot: AskedLoot<'_>) -> Result<bool, Refused> {
        let predicate = self.predicate(loot.table)?;
        // A written predicate draws from one sequence of the plugin.
        let name = match compute::written(loot.table) {
            Some(_) => id("minecraft:predicate"),
            None => id(loot.table),
        };
        Ok(self.in_context(&loot, &name, |tables, context, random| {
            predicate.test(&mut Env {
                data: &tables.data,
                context,
                random,
            })
        }))
    }

    /// [`LootBook::modify`](orewyn_shared::world::loot::LootBook::modify).
    pub(super) fn modify(
        &mut self,
        loot: AskedLoot<'_>,
        stacks: &[LootStack],
    ) -> Result<Vec<LootStack>, Refused> {
        let modifier = self.modifier(loot.table)?;
        // A written modifier draws from one sequence of the plugin.
        let name = match compute::written(loot.table) {
            Some(_) => id("minecraft:item_modifier"),
            None => id(loot.table),
        };
        Ok(self.in_context(&loot, &name, |tables, context, random| {
            let data = &tables.data;
            let mut env = Env {
                data,
                context,
                random,
            };
            stacks
                .iter()
                .map(|stack| {
                    let mut stack = tool(stack);
                    modifier.apply(&mut stack, &mut env);
                    data.items.strip_defaults(&mut stack);
                    neutral(&stack)
                })
                .collect()
        }))
    }
}
