//! The drops the vanilla server's own classes produced for every table
//! (`reference/LootReference.java`, output in `reference/loot.txt`).

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a test fails with a message"
)]

use crate::vanilla::loot::common;

use std::sync::Arc;

use orewyn::vanilla::loot::{
    BlockState, ItemStack, LootContext, LootTables, RandomSequences, Roller, fill, id,
};
use orewyn::vanilla::worldgen::random::LegacyRandom;
use serde_json::{Value, json};

const REFERENCE: &str = include_str!("../../../../reference/vanilla/loot.txt");

fn json_of(stacks: &[ItemStack]) -> Value {
    stacks.iter().map(ItemStack::to_json).collect()
}

fn tool(name: &str) -> Option<ItemStack> {
    let (item, enchantment) = match name {
        "shears" => ("shears", None),
        "fortune" => ("diamond_pickaxe", Some(("minecraft:fortune", 3))),
        "silk" => ("diamond_pickaxe", Some(("minecraft:silk_touch", 1))),
        _ => return None,
    };
    let mut stack = ItemStack::new(id(item), 1);
    if let Some((enchantment, level)) = enchantment {
        let levels = json!({ enchantment: level });
        stack
            .components
            .insert(id("enchantments"), Arc::new(levels));
    }
    Some(stack)
}

/// `minecraft:wheat[age=7]` as the block and its properties.
fn state(text: &str) -> Option<(&str, Vec<(&str, &str)>)> {
    if text == "-" {
        return None;
    }
    let (block, rest) = text.split_once('[')?;
    let properties = rest.trim_end_matches(']').split(',');
    Some((
        block,
        properties.filter_map(|p| p.split_once('=')).collect(),
    ))
}

struct Line<'a>(Vec<&'a str>);

impl<'a> Line<'a> {
    fn field(&self, at: usize) -> &'a str {
        self.0.get(at).copied().expect("a field of the reference")
    }

    fn expected(&self) -> Value {
        let last = self.0.last().expect("fields");
        serde_json::from_str(last).expect("JSON drops")
    }
}

fn lines(kind: &str) -> impl Iterator<Item = Line<'static>> {
    let lines = REFERENCE.lines().map(|l| Line(l.split('\t').collect()));
    let kind = kind.to_owned();
    lines.filter(move |l| l.field(0) == kind)
}

fn roll_line<'t>(tables: &'t LootTables, roller: &mut Roller<'t>, line: &Line<'_>) -> Value {
    let table = tables.get(line.field(1)).expect("the table");
    let tool = tool(line.field(5));
    let state = state(line.field(6));
    let context = LootContext {
        luck: line.field(3).parse().expect("luck"),
        explosion_radius: line.field(4).parse().ok(),
        tool: tool.as_ref(),
        block_state: state
            .as_ref()
            .map(|(block, properties)| BlockState { block, properties }),
        ..LootContext::default()
    };
    let mut random = LegacyRandom::new(line.field(2).parse().expect("seed"));
    let mut out = Vec::new();
    roller.roll(table, &context, &mut random, &mut out);
    json_of(&out)
}

#[test]
fn every_table_drops_what_vanilla_drops_for_a_seed() {
    let Some(tables) = common::tables() else {
        return;
    };
    let mut roller = tables.roller();
    let mut wrong = Vec::new();
    let mut checked = std::collections::BTreeSet::new();
    for line in lines("roll") {
        let got = roll_line(tables, &mut roller, &line);
        checked.insert(line.field(1));
        if got != line.expected() {
            wrong.push(format!("{}\n  got {got}", line.0.join(" ")));
        }
    }
    assert_eq!(
        checked.len(),
        tables.iter().count(),
        "tables in the reference"
    );
    let shown = wrong.iter().take(8).cloned().collect::<Vec<_>>().join("\n");
    assert!(wrong.is_empty(), "{} rolls differ:\n{shown}", wrong.len());
}

#[test]
fn named_sequences_continue_as_vanilla_continues_them() {
    let Some(tables) = common::tables() else {
        return;
    };
    let mut roller = tables.roller();
    let mut sequences: Option<(&str, RandomSequences)> = None;
    let mut count = 0;
    for line in lines("seq") {
        let world = line.field(1);
        if sequences.as_ref().is_none_or(|(w, _)| *w != world) {
            let seed = world.parse().expect("world seed");
            sequences = Some((world, RandomSequences::new(seed)));
        }
        let (_, sequences) = sequences.as_mut().expect("set above");
        let table = tables.get(line.field(2)).expect("the table");
        let name = table.random_sequence().expect("a sequence");
        let mut out = Vec::new();
        let context = LootContext::default();
        roller.roll(table, &context, sequences.get(name), &mut out);
        assert_eq!(json_of(&out), line.expected(), "{world} {}", table.id());
        count += 1;
    }
    assert!(count > 40);
}

#[test]
fn chests_fill_their_slots_as_vanilla_fills_them() {
    let Some(tables) = common::tables() else {
        return;
    };
    let mut roller = tables.roller();
    let mut count = 0;
    for line in lines("fill") {
        let table = tables.get(line.field(1)).expect("the table");
        let mut random = LegacyRandom::new(line.field(2).parse().expect("seed"));
        let mut out = Vec::new();
        roller.roll(table, &LootContext::default(), &mut random, &mut out);
        let free = (0..27).filter(|slot| *slot != 3).collect();
        let placed = fill(out, free, &mut random);
        let got: Value = placed
            .iter()
            .map(|(slot, stack)| json!([slot, stack.to_json()]))
            .collect();
        assert_eq!(got, line.expected(), "{} {}", table.id(), line.field(2));
        count += 1;
    }
    assert!(count > 100);
}

#[test]
fn every_table_file_loads() {
    let Some(tables) = common::tables() else {
        return;
    };
    let header = REFERENCE.lines().find_map(|l| l.strip_prefix("# tables "));
    let count = header.and_then(|n| n.parse::<usize>().ok());
    assert_eq!(Some(tables.iter().count()), count);
}
