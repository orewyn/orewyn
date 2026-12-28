//! The predicates and item modifiers that a plugin names, of vanilla or of a data pack
//! ([loot](../../../../docs/design/loot.md)).
//!
//! `ponytail:` the file is parsed for each call. Upgrade path: keep what it was parsed to.

use orewyn_shared::world::loot::{AskedLoot, LootStack, Named, Refused};

use super::State;
use super::rolls::{neutral, tool};
use crate::vanilla::loot::condition::{Condition, Predicates};
use crate::vanilla::loot::function::Function;
use crate::vanilla::loot::item::{Id, id};
use crate::vanilla::loot::roll::Env;

impl State {
    fn predicate(&self, name: &Id) -> Result<Condition, Refused> {
        let parser = Predicates::new(&self.tables.library, &self.tables.data);
        parser.named(name, name).map_err(|e| e.to_string())
    }

    fn modifier(&self, name: &Id) -> Result<Function, Refused> {
        let parser = Predicates::new(&self.tables.library, &self.tables.data);
        parser.modifier(name, name).map_err(|e| e.to_string())
    }

    /// [`LootBook::offsets`](orewyn_shared::world::loot::LootBook::offsets).
    pub(super) fn offsets(&self, what: Named, name: &str) -> Result<Vec<[i32; 3]>, Refused> {
        let name = id(name);
        let mut out = Vec::new();
        match what {
            Named::Predicate => self.predicate(&name)?.offsets(&mut out),
            Named::Modifier => self.modifier(&name)?.offsets(&mut out),
        }
        out.sort_unstable();
        out.dedup();
        Ok(out)
    }

    /// [`LootBook::test`](orewyn_shared::world::loot::LootBook::test).
    pub(super) fn test(&mut self, loot: AskedLoot<'_>) -> Result<bool, Refused> {
        let name = id(loot.table);
        let predicate = self.predicate(&name)?;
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
        let name = id(loot.table);
        let modifier = self.modifier(&name)?;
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
