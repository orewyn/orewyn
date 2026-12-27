//! The tables of an instance with the edits of its plugins.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::path::Path;

use orewyn_behaviour::loot::Book;
use orewyn_shared::world::loot::{BlockLoot, EntityLoot, FishingLoot, LootBook, LootStack, Slayer};

const DIRT: &str = "minecraft:blocks/dirt";

fn book() -> Option<Book> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    if !dir.join("data/minecraft/loot_table").is_dir() {
        eprintln!("data/vanilla/26.4.1 has no loot tables: run `cargo xtask extract-data`");
        return None;
    }
    Some(Book::new(dir))
}

fn pool(item: &str) -> String {
    format!(r#"{{"rolls":1,"entries":[{{"type":"item","name":"{item}"}}]}}"#)
}

/// The items of one roll with seed 1.
fn items(book: &Book, table: &str) -> Vec<String> {
    let lines = book.roll(table, 1).unwrap();
    lines
        .lines()
        .map(|l| {
            l.split('\t')
                .next()
                .unwrap()
                .trim_start_matches("minecraft:")
        })
        .map(str::to_owned)
        .collect()
}

#[test]
fn pools_of_two_plugins_stay_in_plugin_order_and_a_pool_added_again_replaces_itself() {
    let Some(book) = book() else { return };
    book.add_pool("b:two", DIRT, "gem", &pool("emerald"))
        .unwrap();
    book.add_pool("a:one", DIRT, "gem", &pool("stick")).unwrap();
    book.add_pool("a:one", DIRT, "gem", &pool("diamond"))
        .unwrap();
    assert_eq!(items(&book, DIRT), ["dirt", "diamond", "emerald"]);
    book.forget("a:one");
    assert_eq!(items(&book, DIRT), ["dirt", "emerald"]);
}

#[test]
fn the_last_plugin_replaces_a_table_and_keeps_every_pool() {
    let Some(book) = book() else { return };
    let table = |item| format!(r#"{{"pools":[{}]}}"#, pool(item));
    book.set("b:two", DIRT, &table("emerald")).unwrap();
    book.set("a:one", DIRT, &table("stick")).unwrap();
    book.add_pool("a:one", DIRT, "more", &pool("diamond"))
        .unwrap();
    assert_eq!(items(&book, DIRT), ["emerald", "diamond"]);
    book.forget("b:two");
    assert_eq!(items(&book, DIRT), ["stick", "diamond"]);
}

#[test]
fn a_new_table_goes_with_its_plugin_and_comes_back_for_the_tables_that_name_it() {
    let Some(book) = book() else { return };
    let gift = format!(r#"{{"pools":[{}]}}"#, pool("stick"));
    let names_it = r#"{"rolls":1,"entries":[{"type":"loot_table","value":"test:gift"}]}"#;
    book.set("a:one", "test:gift", &gift).unwrap();
    book.add_pool("b:two", DIRT, "gift", names_it).unwrap();
    assert_eq!(items(&book, DIRT), ["dirt", "stick"]);
    book.forget("a:one");
    assert!(book.roll("test:gift", 1).is_err());
    assert_eq!(items(&book, DIRT), ["dirt"]);
    book.set("a:one", "test:gift", &gift).unwrap();
    assert_eq!(items(&book, "test:gift"), ["stick"]);
}

#[test]
fn a_wrong_edit_is_refused_and_changes_nothing() {
    let Some(book) = book() else { return };
    let own = r#"{"pools":[{"rolls":1,"entries":[{"type":"loot_table","value":"minecraft:blocks/dirt"}]}]}"#;
    let cases = [
        book.set("a:one", DIRT, "not json"),
        book.set("a:one", DIRT, &pool("no_such_item")),
        book.set("a:one", DIRT, own),
        book.set("a:one", DIRT, &" ".repeat(65 * 1024)),
        book.add_pool("a:one", "test:none", "gem", &pool("diamond")),
    ];
    for (i, case) in cases.into_iter().enumerate() {
        assert!(case.is_err(), "case {i}");
    }
    assert_eq!(items(&book, DIRT), ["dirt"]);
    assert!(book.roll("test:none", 1).is_err());
    assert!(book.vanilla("minecraft:../../../version").is_err());
}

#[test]
fn a_table_that_asks_for_billions_of_rolls_or_items_is_cut_off() {
    let Some(book) = book() else { return };
    let table = r#"{"pools":[{"rolls":2000000000,"entries":[{"type":"item","name":"stick",
        "modifier":{"type":"set_count","count":2000000000}}]}]}"#;
    book.set("a:one", "test:many", table).unwrap();
    let lines = book.roll("test:many", 1).unwrap();
    assert!(lines.lines().count() <= 4096 * 64, "{}", lines.len());
}

#[test]
fn a_block_gives_its_own_drop_to_silk_touch() {
    let Some(book) = book() else { return };
    let drops = |components: &str| {
        let tool = LootStack {
            item: "minecraft:netherite_pickaxe".to_owned(),
            count: 1,
            components: components.to_owned(),
        };
        let loot = BlockLoot {
            block_entity: None,
            world: "w",
            world_seed: 1,
            block: "minecraft:stone",
            properties: &[],
            tool: Some(&tool),
            by_player: true,
            explosion_radius: None,
        };
        let drops = book.block_drops(loot).unwrap();
        drops.into_iter().map(|s| s.item).collect::<Vec<_>>()
    };
    assert_eq!(drops("{}"), ["minecraft:cobblestone"]);
    let silk = r#"{"minecraft:enchantments":{"minecraft:silk_touch":1}}"#;
    assert_eq!(drops(silk), ["minecraft:stone"]);
}

/// The items of one catch in a world of seed 1.
fn catch(book: &Book, plugin: Option<&str>) -> Vec<LootStack> {
    let rod = LootStack {
        item: "minecraft:fishing_rod".to_owned(),
        count: 1,
        components: "{}".to_owned(),
    };
    let loot = FishingLoot {
        table: "minecraft:gameplay/fishing",
        world: "w",
        world_seed: 1,
        plugin,
        tool: &rod,
        luck: 0.0,
        open_water: true,
        biome: None,
    };
    book.fishing(loot).unwrap()
}

#[test]
fn the_catches_of_a_plugin_move_nothing_under_the_game() {
    let (Some(alone), Some(shared)) = (book(), book()) else {
        return;
    };
    let game: Vec<_> = (0..16).map(|_| catch(&alone, None)).collect();
    let mut plugin = Vec::new();
    let beside: Vec<_> = (0..16)
        .map(|_| {
            plugin.push(catch(&shared, Some("a:b")));
            catch(&shared, None)
        })
        .collect();
    assert_eq!(beside, game);
    // Its own sequences are seeded as the world's are.
    assert_eq!(plugin, game);
}

/// What a mob that a player killed drops, for a last blow of `damage` by `direct`.
fn drops_of(book: &Book, entity: &str, damage: &str, direct: Option<&str>) -> Vec<String> {
    let loot = EntityLoot {
        world: "w",
        world_seed: 1,
        entity,
        color: None,
        variant: None,
        sheared: false,
        size: None,
        on_fire: false,
        killer: Some(Slayer::Player(None)),
        direct,
        damage: Some(damage),
        by_player: true,
        table: None,
    };
    let drops = book.entity_drops(loot).unwrap();
    drops.into_iter().map(|s| s.item).collect()
}

#[test]
fn a_table_reads_the_damage_type_and_the_direct_entity_of_the_last_blow() {
    let Some(book) = book() else { return };
    let disc = "minecraft:music_disc_tears".to_owned();
    let ghast = |damage, direct| drops_of(&book, "minecraft:ghast", damage, direct);
    let returned = ghast("minecraft:fireball", Some("minecraft:fireball"));
    assert!(returned.contains(&disc), "{returned:?}");
    assert!(!ghast("minecraft:player_attack", None).contains(&disc));
    let bowl = "minecraft:bowl".to_owned();
    let turtle = |damage| drops_of(&book, "minecraft:turtle", damage, None);
    assert!(turtle("minecraft:lightning_bolt").contains(&bowl));
    assert!(!turtle("minecraft:player_attack").contains(&bowl));
}

/// What the table `table` gives for a living mob of `entity` and `variant`.
fn rolled(book: &Book, entity: &str, variant: &str, table: &str) -> Vec<String> {
    let loot = EntityLoot {
        world: "w",
        world_seed: 1,
        entity,
        color: None,
        variant: Some(variant),
        sheared: false,
        size: None,
        on_fire: false,
        killer: None,
        direct: None,
        damage: None,
        by_player: false,
        table: Some(table),
    };
    let drops = book.entity_drops(loot).unwrap();
    drops.into_iter().map(|s| s.item).collect()
}

#[test]
fn a_table_reads_the_variant_of_a_living_mob() {
    let Some(book) = book() else { return };
    let egg = |variant| {
        let table = "minecraft:gameplay/chicken_lay";
        rolled(&book, "minecraft:chicken", variant, table)
    };
    assert_eq!(egg("minecraft:warm"), ["minecraft:brown_egg"]);
    assert_eq!(egg("minecraft:cold"), ["minecraft:blue_egg"]);
    let table = "minecraft:shearing/mooshroom";
    let red = rolled(&book, "minecraft:mooshroom", "red", table);
    assert!(red.iter().all(|i| i == "minecraft:red_mushroom") && !red.is_empty());
}
