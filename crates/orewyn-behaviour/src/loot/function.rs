//! Loot functions, the `modifier` of a table, pool or entry
//! ([loot](../../../docs/design/loot.md#functions)).

mod apply;
pub(crate) mod enchant;
mod parse;
mod parse_stack;

use crate::vanilla::loot::condition::Condition;
use crate::vanilla::loot::item::{Components, Id};
use crate::vanilla::loot::number::{Float, Int};
use crate::vanilla::loot::predicate::ItemPredicate;

/// How `apply_bonus` changes a count for an enchantment level.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Formula {
    OreDrops,
    UniformBonus(i32),
    Binomial { extra: i32, probability: f32 },
}

#[derive(Clone, Debug)]
pub(crate) enum Op {
    Sequence(Vec<Function>),
    SetCount(Int, bool),
    ExplosionDecay,
    ApplyBonus(Id, Formula),
    EnchantedCountIncrease {
        enchantment: Id,
        count: Float,
        limit: i32,
    },
    LimitCount(Option<Int>, Option<Int>),
    Discard,
    Filtered {
        filter: Box<ItemPredicate>,
        on_pass: Option<Box<Function>>,
        on_fail: Option<Box<Function>>,
    },
    SetDamage(Float, bool),
    SetPotion(Id),
    SetStewEffect(Vec<(Id, Int)>),
    SetOminousBottleAmplifier(Int),
    SetInstrument(Vec<Id>),
    SetComponents(Components),
    CopyState(Vec<String>),
    CopyComponents(Option<Vec<Id>>, Vec<Id>),
    SetEnchantments(Vec<(Id, Int)>, bool),
    /// The options as positions in the enchantment registry, and `only_compatible`.
    EnchantRandomly(Vec<usize>, bool),
    EnchantWithLevels(Int, Vec<usize>),
    FurnaceSmelt(bool),
    ExplorationMap {
        destination: String,
        decoration: String,
        zoom: i32,
        skip_existing: bool,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct Function {
    pub(crate) condition: Option<Condition>,
    pub(crate) op: Op,
}

impl Function {
    /// Adds the offsets at which the conditions of this ask the world.
    pub(crate) fn offsets(&self, out: &mut Vec<[i32; 3]>) {
        if let Some(condition) = &self.condition {
            condition.offsets(out);
        }
        match &self.op {
            Op::Sequence(functions) => functions.iter().for_each(|f| f.offsets(out)),
            Op::Filtered {
                on_pass, on_fail, ..
            } => on_pass.iter().chain(on_fail).for_each(|f| f.offsets(out)),
            _ => {}
        }
    }
}
