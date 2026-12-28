//! What the special recipes make of stacks and their components.

use std::sync::Arc;

use crate::model::item::{ItemKind, ItemStack, SpecialRecipe};
use crate::tag::list;
use crate::wire::{Nbt, NbtCompound};

use super::stack::{components, with};
use super::{Special, Trim};

fn kind(name: &str, id: i32) -> Arc<ItemKind> {
    let mut item = ItemKind::plain(format!("minecraft:{name}"), id, 64);
    item.dye = (name == "red_dye").then_some(14);
    Arc::new(item)
}

fn stack(kind: &Arc<ItemKind>) -> ItemStack {
    ItemStack::new(kind, 1).unwrap()
}

#[test]
fn dyeing_takes_the_tint_and_keeps_the_other_components() {
    let (boots, dye) = (kind("leather_boots", 1), kind("red_dye", 2));
    let recipe = Special::Dye {
        target: [1].into(),
        dye: [2].into(),
        result: Arc::clone(&boots),
    };
    let named = NbtCompound::new().with("minecraft:custom_name", Nbt::String("Left".into()));
    let (worn, red) = (with(&boots, 1, 3, &named).unwrap(), stack(&dye));
    let made = recipe.craft(&[Some(&worn), Some(&red)], 2).unwrap().stack;
    let kept = components(&made);
    assert_eq!(kept.get("minecraft:dyed_color"), Some(&Nbt::Int(0xB0_2E26)));
    assert!(kept.get("minecraft:custom_name").is_some());
    assert_eq!(made.damage, 3);
    assert!(recipe.craft(&[Some(&worn)], 2).is_none());
}

#[test]
fn a_copied_banner_keeps_the_one_that_was_copied() {
    let banner = kind("white_banner", 1);
    let recipe = Special::BannerCopy {
        banner: [1].into(),
        result: Arc::clone(&banner),
    };
    let layer = Nbt::Compound(NbtCompound::new());
    let pattern = NbtCompound::new().with("minecraft:banner_patterns", list(vec![layer]));
    let (source, blank) = (with(&banner, 1, 0, &pattern).unwrap(), stack(&banner));
    let made = recipe.craft(&[Some(&blank), Some(&source)], 2).unwrap();
    assert_eq!((made.stack, made.keep), (source, vec![1]));
    assert!(recipe.craft(&[Some(&blank), Some(&blank)], 2).is_none());
}

#[test]
fn a_repair_adds_what_is_left_and_a_twentieth() {
    let mut pickaxe = ItemKind::plain("minecraft:iron_pickaxe", 1, 1);
    pickaxe.max_damage = 100;
    let pickaxe = Arc::new(pickaxe);
    let mut worn = stack(&pickaxe);
    worn.damage = 90;
    let made = Special::Repair
        .craft(&[Some(&worn), Some(&worn)], 2)
        .unwrap();
    assert_eq!(made.stack.damage, 75);
}

#[test]
fn a_trim_keeps_the_base_and_is_not_applied_twice() {
    let (template, boots) = (kind("bolt_template", 1), kind("iron_boots", 2));
    let mut diamond = ItemKind::plain("minecraft:diamond", 3, 64);
    diamond.trim_material = Some("minecraft:diamond".into());
    let diamond = Arc::new(diamond);
    let recipe = Trim {
        inputs: [[1].into(), [2].into(), [3].into()],
        pattern: "minecraft:bolt".into(),
    };
    let named = NbtCompound::new().with("minecraft:custom_name", Nbt::String("Left".into()));
    let worn = with(&boots, 1, 3, &named).unwrap();
    let (template, gem) = (stack(&template), stack(&diamond));
    let trim = |base: &ItemStack, gem: &ItemStack| {
        let grid = [Some(&template), Some(base), Some(gem)];
        recipe.craft(&grid, 3).map(|made| made.stack)
    };
    let made = trim(&worn, &gem).unwrap();
    assert_eq!((made.damage, made.count), (3, 1));
    let kept = components(&made);
    assert!(kept.get("minecraft:custom_name").is_some());
    let Some(Nbt::Compound(put)) = kept.get("minecraft:trim") else {
        panic!("no trim: {kept:?}");
    };
    assert_eq!(
        put.get("material"),
        Some(&Nbt::String("minecraft:diamond".into()))
    );
    assert_eq!(
        put.get("pattern"),
        Some(&Nbt::String("minecraft:bolt".into()))
    );
    assert!(trim(&made, &gem).is_none());
    // A stack that lost its component gives no material.
    let lost = NbtCompound::new().with(
        "!minecraft:provides_trim_material",
        Nbt::Compound(NbtCompound::new()),
    );
    let dull = with(&diamond, 1, 0, &lost).unwrap();
    assert!(trim(&worn, &dull).is_none());
}
