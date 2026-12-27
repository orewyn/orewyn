use crate::vanilla::rules::border::Border;
use crate::vanilla::rules::game_rules::{
    GameRules, KEEP_INVENTORY, MAX_MINECART_SPEED, RANDOM_TICK_SPEED, RuleValue,
};
use orewyn_shared::world::weather::Weather;

use super::*;
use crate::model::tickets::{Ticket, TicketKind};
use crate::wire::NbtList;
use orewyn_shared::world::ChunkPos;

/// What the vanilla codecs wrote for the same values.
const VANILLA: &str =
    include_str!("../../../../../orewyn-behaviour/tests/vanilla/rules/data/saved.tsv");
const OVERWORLD: &str = "minecraft:overworld";

/// The `data` compound as the lines of the oracle.
fn lines(path: &Path, file: &str) -> Vec<String> {
    let data = read_data(path).unwrap().unwrap();
    let mut lines: Vec<String> = data
        .iter()
        .map(|(k, v)| {
            let (kind, value) = match v {
                Nbt::Byte(v) => ("BYTE", format!("{v}b")),
                Nbt::Int(v) => ("INT", v.to_string()),
                Nbt::Long(v) => ("LONG", format!("{v}L")),
                Nbt::Double(v) => ("DOUBLE", format!("{v:?}d")),
                other => panic!("{other:?}"),
            };
            format!("{file}\t{k}\t{kind}\t{value}")
        })
        .collect();
    lines.sort();
    lines
}

fn vanilla(file: &str) -> Vec<String> {
    let start = format!("{file}\t");
    VANILLA
        .lines()
        .filter(|l| l.starts_with(&start))
        .map(str::to_owned)
        .collect()
}

fn folder() -> (tempfile::TempDir, WorldFolder) {
    let dir = tempfile::tempdir().unwrap();
    let world = WorldFolder::new(dir.path());
    (dir, world)
}

#[test]
fn a_world_without_the_files_has_nothing_saved() {
    let (_dir, world) = folder();
    assert_eq!(world.read_game_rules().unwrap(), None);
    assert_eq!(world.read_weather().unwrap(), None);
    assert_eq!(world.read_world_border(OVERWORLD).unwrap(), None);
}

#[test]
fn the_files_are_where_vanilla_keeps_them() {
    let (dir, world) = folder();
    world.write_game_rules(&GameRules::default(), 1).unwrap();
    world.write_weather(&Weather::default(), 1).unwrap();
    world
        .write_world_border(OVERWORLD, &Border::default(), 1)
        .unwrap();
    for file in ["game_rules", "weather", "world_border"] {
        assert!(VANILLA.contains(&format!("path\t{file}\tminecraft:{file}\n")));
    }
    for path in [
        "data/minecraft/game_rules.dat",
        "data/minecraft/weather.dat",
        "dimensions/minecraft/overworld/data/minecraft/world_border.dat",
    ] {
        assert!(dir.path().join(path).exists(), "{path}");
    }
}

#[test]
fn the_keys_types_and_values_are_vanillas() {
    let (dir, world) = folder();
    let weather = Weather {
        clear_weather_time: 5,
        rain_time: 1200,
        thunder_time: 3400,
        raining: true,
        thundering: false,
    };
    world.write_weather(&weather, 1).unwrap();
    world.write_game_rules(&GameRules::default(), 1).unwrap();
    let mut border = Border::default();
    (border.damage_per_block, border.safe_zone) = (0.5, 2.0);
    (border.warning_blocks, border.warning_time) = (9, 40);
    border.set_center(10.5, -4.0);
    border.lerp_size(64.0, 8.0, 100);
    border.tick();
    world.write_world_border(OVERWORLD, &border, 1).unwrap();
    let data = dir.path().join(DATA);
    let dimension = world.dimension_dir(OVERWORLD).unwrap().join(DATA);
    for (path, file) in [
        (data.join("weather.dat"), "weather"),
        (data.join("game_rules.dat"), "game_rules"),
        (dimension.join("world_border.dat"), "world_border"),
    ] {
        assert_eq!(lines(&path, file), vanilla(file), "{file}");
    }
    assert_eq!(world.read_weather().unwrap(), Some(weather));
    let back = world.read_world_border(OVERWORLD).unwrap().unwrap();
    assert_eq!(back.settings(), border.settings());
}

#[test]
fn changed_rules_come_back_and_unknown_keys_stay() {
    let (dir, world) = folder();
    let path = dir.path().join("data/minecraft/game_rules.dat");
    write_data(&path, 1, vec![("pack:rule", Nbt::Int(7))]).unwrap();
    let mut rules = GameRules::default();
    for (rule, value) in [
        (KEEP_INVENTORY.rule(), RuleValue::Bool(true)),
        (RANDOM_TICK_SPEED.rule(), RuleValue::Int(100)),
        (MAX_MINECART_SPEED.rule(), RuleValue::Int(20)),
    ] {
        let _ = rules.set(rule, value).unwrap();
    }
    world.write_game_rules(&rules, 2).unwrap();
    assert_eq!(world.read_game_rules().unwrap(), Some(rules));
    let data = read_data(&path).unwrap().unwrap();
    assert_eq!(data.get("pack:rule"), Some(&Nbt::Int(7)));
}

#[test]
fn a_wrong_value_is_refused() {
    let (dir, world) = folder();
    let path = dir.path().join("data/minecraft/game_rules.dat");
    let bad = vec![("minecraft:max_snow_accumulation_height", Nbt::Int(9))];
    write_data(&path, 1, bad).unwrap();
    let error = world.read_game_rules().unwrap_err().to_string();
    assert!(error.contains("max_snow_accumulation_height"), "{error}");
    let path = dir.path().join("data/minecraft/weather.dat");
    write_gzip_nbt(&path, &NbtCompound::new()).unwrap();
    assert!(world.read_weather().is_err());
}

/// One entry as vanilla 26.4.1 wrote it after `forceload add` and a travel.
fn vanilla_ticket(kind: &str, x: i32, z: i32, level: i32, left: Option<i64>) -> Nbt {
    let mut entry = NbtCompound::new()
        .with("type", Nbt::String(kind.to_owned()))
        .with("chunk_pos", Nbt::IntArray(vec![x, z]))
        .with("level", Nbt::Int(level));
    if let Some(left) = left {
        entry.insert("ticks_left", Nbt::Long(left));
    }
    Nbt::Compound(entry)
}

#[test]
fn tickets_are_vanillas_entries_and_other_types_stay() {
    let (dir, world) = folder();
    let path = dir
        .path()
        .join("dimensions/minecraft/overworld/data/minecraft/chunk_tickets.dat");
    assert_eq!(world.read_tickets(OVERWORLD).unwrap(), []);
    let other = vanilla_ticket("minecraft:ender_pearl", 5, 5, 31, Some(40));
    let forced = vanilla_ticket("minecraft:forced", 7, -6, 31, None);
    let portal = vanilla_ticket("minecraft:portal", -1, 0, 30, Some(209));
    let list = |entries: Vec<Nbt>| Nbt::List(NbtList::new(entries).unwrap());
    let written = vec![other.clone(), forced.clone(), portal.clone()];
    write_data(&path, 1, vec![("tickets", list(written))]).unwrap();

    let tickets = world.read_tickets(OVERWORLD).unwrap();
    assert_eq!(
        tickets,
        [
            Ticket {
                kind: TicketKind::Forced,
                chunk: ChunkPos { x: 7, z: -6 },
                ticks_left: 0
            },
            Ticket {
                kind: TicketKind::Portal,
                chunk: ChunkPos { x: -1, z: 0 },
                ticks_left: 209
            },
        ]
    );
    world.write_tickets(OVERWORLD, &tickets, 1).unwrap();
    let data = read_data(&path).unwrap().unwrap();
    assert_eq!(
        data.get("tickets"),
        Some(&list(vec![other, forced, portal]))
    );
}
