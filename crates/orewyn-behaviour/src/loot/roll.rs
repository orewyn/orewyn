//! Rolling a table: pools, entry choice and the flow of stacks through the functions, in vanilla's
//! order.

mod choose;

use crate::vanilla::loot::context::LootContext;
use crate::vanilla::loot::data::LootData;
use crate::vanilla::loot::entry::{Kind, Leaf, LootTable, Pool};
use crate::vanilla::loot::function::Function;
use crate::vanilla::loot::item::{Id, ItemStack};
use crate::vanilla::loot::random::LootRandom;
use crate::vanilla::loot::tables::LootTables;

/// The most pool rolls of one roll of a table, nested tables included. A table
/// of a plugin can ask for billions; vanilla's ask for a few dozen.
const MAX_POOL_ROLLS: u32 = 4096;

/// The most tables inside each other. A table of a pack can name itself.
pub(crate) const MAX_NESTING: usize = 64;

/// The most stacks that one roll of a table gives, many times what a container holds.
const MAX_STACKS: usize = 4096;

/// The most items that one produced stack is split from.
pub(crate) const MAX_STACK_COUNT: i32 = 4096;

/// What conditions and functions see.
pub(crate) struct Env<'r, 'd> {
    pub(crate) data: &'d LootData,
    pub(crate) context: &'r LootContext<'r>,
    pub(crate) random: &'r mut dyn LootRandom,
}

impl Env<'_, '_> {
    /// The attacker's highest level of `enchantment` in a slot it works in.
    pub(crate) fn attacker_level(&self, enchantment: &str) -> i32 {
        let Some(attacker) = self.context.attacker.filter(|a| a.living) else {
            return 0;
        };
        let enchantments = &self.data.enchantments;
        let definition = enchantments.index(enchantment);
        let Some((_, definition)) = definition.and_then(|i| enchantments.get(i)) else {
            return 0;
        };
        let items = attacker.equipment.iter();
        items
            .filter(|(slot, _)| definition.matches_slot(slot))
            .map(|(_, stack)| crate::vanilla::loot::condition::level_on(stack, enchantment))
            .max()
            .unwrap_or(0)
    }
}

/// The functions that a stack passes on its way out, innermost first.
struct Chain<'a> {
    functions: &'a [Function],
    next: Option<&'a Chain<'a>>,
}

/// An entry that may be chosen in this roll of a pool.
#[derive(Clone, Copy, Debug)]
struct Candidate<'t> {
    weight: i32,
    leaf: &'t Leaf,
    /// The item of an expanded tag.
    item: Option<&'t Id>,
}

/// Rolls tables. It keeps its buffers, so later rolls allocate only for stacks
/// with components.
#[derive(Debug)]
pub struct Roller<'t> {
    tables: &'t LootTables,
    /// The candidates of the pools being rolled, outermost first.
    candidates: Vec<Candidate<'t>>,
    /// Pool rolls that the roll in progress may still make.
    left: u32,
    /// The tables that are open.
    depth: usize,
}

impl<'t> Roller<'t> {
    pub(crate) fn new(tables: &'t LootTables) -> Self {
        Self {
            tables,
            candidates: Vec::new(),
            left: MAX_POOL_ROLLS,
            depth: 0,
        }
    }

    /// Appends the drops of `table` to `out`. Stacks over their maximum size are
    /// split and empty stacks are left out.
    ///
    /// `random` is vanilla's choice for the roll: a
    /// [`LegacyRandom`](crate::vanilla::worldgen::random::LegacyRandom) of the loot seed,
    /// else the table's sequence ([`RandomSequences`](crate::vanilla::loot::RandomSequences)).
    pub fn roll(
        &mut self,
        table: &'t LootTable,
        context: &LootContext<'_>,
        random: &mut dyn LootRandom,
        out: &mut Vec<ItemStack>,
    ) {
        let data = &self.tables.data;
        let mut env = Env {
            data,
            context,
            random,
        };
        self.left = MAX_POOL_ROLLS;
        self.table(table, &mut env, None, &mut |stack, data| {
            split(stack, data, out);
        });
    }

    fn table(
        &mut self,
        table: &'t LootTable,
        env: &mut Env<'_, '_>,
        next: Option<&Chain<'_>>,
        sink: &mut dyn FnMut(ItemStack, &LootData),
    ) {
        if self.depth >= MAX_NESTING {
            return;
        }
        let chain = Chain {
            functions: &table.functions,
            next,
        };
        self.depth += 1;
        for pool in &table.pools {
            self.pool(pool, env, &chain, sink);
        }
        self.depth -= 1;
    }

    fn pool(
        &mut self,
        pool: &'t Pool,
        env: &mut Env<'_, '_>,
        next: &Chain<'_>,
        sink: &mut dyn FnMut(ItemStack, &LootData),
    ) {
        if pool.condition.as_ref().is_some_and(|c| !c.test(env)) {
            return;
        }
        let chain = Chain {
            functions: &pool.functions,
            next: Some(next),
        };
        let rolls = pool.rolls.get(env.random);
        #[expect(clippy::cast_possible_truncation, reason = "Mth.floor")]
        let bonus = (pool.bonus_rolls.get(env.random) * env.context.luck).floor() as i32;
        for _ in 0..rolls.saturating_add(bonus) {
            let Some(left) = self.left.checked_sub(1) else {
                return;
            };
            self.left = left;
            if let Some(chosen) = self.choose(pool, env) {
                self.create(chosen, env, &chain, sink);
            }
        }
    }

    fn create(
        &mut self,
        chosen: Candidate<'t>,
        env: &mut Env<'_, '_>,
        next: &Chain<'_>,
        sink: &mut dyn FnMut(ItemStack, &LootData),
    ) {
        let chain = Chain {
            functions: &chosen.leaf.functions,
            next: Some(next),
        };
        let one = |item: &Id| ItemStack::new(Id::clone(item), 1);
        match (&chosen.leaf.kind, chosen.item) {
            (_, Some(item)) | (Kind::Item(item), None) => emit(one(item), env, &chain, sink),
            (Kind::Tag(items, _), None) => {
                // A big tag makes as many stacks as that many rolls.
                let extra = u32::try_from(items.len().saturating_sub(1)).unwrap_or(u32::MAX);
                self.left = self.left.saturating_sub(extra);
                for item in items {
                    emit(one(item), env, &chain, sink);
                }
            }
            (Kind::Table(at), None) => {
                if let Some(table) = self.tables.tables.get(*at) {
                    self.table(table, env, Some(&chain), sink);
                }
            }
            (Kind::Inline(table), None) => self.table(table, env, Some(&chain), sink),
            (Kind::Dynamic(name), None) => {
                let drops = env.context.dynamic_drops.iter();
                let found = drops.filter(|(n, _)| **n == **name);
                for stack in found.flat_map(|(_, stacks)| *stacks) {
                    emit(stack.clone(), env, &chain, sink);
                }
            }
            (Kind::Empty, None) => {}
        }
    }
}

/// Passes a new stack through every function around it.
fn emit(
    mut stack: ItemStack,
    env: &mut Env<'_, '_>,
    chain: &Chain<'_>,
    sink: &mut dyn FnMut(ItemStack, &LootData),
) {
    let mut link = Some(chain);
    while let Some(chain) = link {
        for function in chain.functions {
            function.apply(&mut stack, env);
        }
        link = chain.next;
    }
    sink(stack, env.data);
}

/// Splits stacks above the maximum size before they leave the table.
fn split(mut stack: ItemStack, data: &LootData, out: &mut Vec<ItemStack>) {
    data.items.strip_defaults(&mut stack);
    // Every item stacks to one, so a single item needs no lookup.
    let max = if stack.count > 1 {
        data.items.max_stack(&stack).max(1)
    } else {
        1
    };
    stack.count = stack.count.min(MAX_STACK_COUNT);
    while stack.count > max && out.len() < MAX_STACKS {
        let mut part = stack.clone();
        part.count = max;
        stack.count -= max;
        out.push(part);
    }
    if !stack.is_empty() && out.len() < MAX_STACKS {
        out.push(stack);
    }
}
