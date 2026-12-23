//! What the special recipes make of stacks and their components.

use std::sync::Arc;

use orewyn_model::item::{ItemKind, ItemStack, SpecialRecipe};
use orewyn_protocol::{Nbt, NbtCompound};

use super::Special;
use super::stack::{components, list, with};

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
    assert_eq!((made.stack, made.keep), (source.clone(), vec![1]));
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
