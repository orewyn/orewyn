use super::*;
use crate::model::Effect;
use crate::model::item::{BookSettings, ItemStack};
use crate::wire::encode_to_vec;

fn died() -> BlockPlace {
    BlockPlace {
        dimension: "minecraft:the_nether".to_owned(),
        pos: [-3, 40, 7],
    }
}

fn home() -> RespawnPoint {
    RespawnPoint {
        dimension: "minecraft:overworld".to_owned(),
        pos: [1, 64, -2],
        yaw: 90.0,
        pitch: -30.0,
        forced: false,
    }
}

/// Vanilla's keys, and none for an empty shoulder.
fn hearts() -> SavedAttribute {
    SavedAttribute {
        name: "max_health".to_owned(),
        base: Some(30.0),
        modifiers: Vec::new(),
    }
}

fn assert_shoulders(raw: &NbtCompound) {
    let parrot = Nbt::Compound(parrot());
    assert_eq!(raw.get("ShoulderEntityRight"), Some(&parrot));
    assert_eq!(raw.get("ShoulderEntityLeft"), None);
}

fn parrot() -> NbtCompound {
    NbtCompound::new()
        .with("id", Nbt::String("minecraft:parrot".to_owned()))
        .with("Variant", Nbt::Int(2))
}

/// When the file of a player was changed, after it was set back and the same player written.
fn written_again() -> Result<std::time::SystemTime, Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let world = WorldFolder::new(dir.path());
    let uuid = Uuid::from_u128(1);
    let items = ItemTable::default();
    let mut nbt = NbtCompound::new();
    nbt.insert("Dimension", Nbt::String("minecraft:overworld".to_owned()));
    let three = vec![Nbt::Double(0.0); 3];
    nbt.insert("Pos", list(three));
    nbt.insert("Rotation", list(vec![Nbt::Float(0.0); 2]));
    nbt.insert("playerGameType", Nbt::Int(0));
    let path = world.player_dat(uuid);
    write_gzip_nbt(&path, &nbt)?;
    let data = world.read_player(uuid, &items)?.ok_or("no player")?;
    world.write_player(uuid, &data, 1)?;
    let old = std::time::SystemTime::UNIX_EPOCH;
    let file = std::fs::File::options().write(true).open(&path)?;
    file.set_modified(old)?;
    world.write_player(uuid, &data, 1)?;
    Ok(std::fs::metadata(&path)?.modified()?)
}

#[test]
fn a_file_that_holds_the_player_already_is_not_written() {
    let untouched = std::time::SystemTime::UNIX_EPOCH;
    assert_eq!(written_again().ok(), Some(untouched));
}

/// Any compound: the file does not read what the vehicle holds.
fn vehicle() -> RootVehicle {
    RootVehicle {
        attach: [7; 16],
        entity: encode_to_vec(&NbtCompound::new().with("Damage", Nbt::Float(1.0))),
    }
}

#[test]
fn player_data_round_trips_and_keeps_unknown_keys() {
    let dir = tempfile::tempdir().unwrap();
    let world = WorldFolder::new(dir.path());
    let uuid = Uuid::from_u128(7);
    let table = ItemTable::new([crate::model::item::ItemKind::plain(
        "minecraft:stick",
        1,
        64,
    )]);
    let stick = ItemStack::new(table.get("stick").unwrap(), 3).unwrap();
    assert_eq!(world.read_player(uuid, &table).unwrap(), None);
    let mut speed = EffectInstance::new(Effect::Speed, 1, 200);
    speed.hidden = Some(Box::new(EffectInstance::new(Effect::Speed, 0, 900)));
    let data = PlayerData {
        effects: vec![speed],
        root_vehicle: Some(vehicle()),
        health: 7.5,
        absorption: 4.0,
        recipes: RecipeBook {
            known: ["minecraft:oak_door".to_owned()].into(),
            highlight: ["minecraft:oak_door".to_owned()].into(),
            settings: std::array::from_fn(|i| BookSettings {
                open: i % 2 == 0,
                filtering: i < 2,
            }),
        },
        dimension: "minecraft:overworld".into(),
        position: [1.5, 64.0, -2.0],
        rotation: [90.0, 10.0],
        game_type: 1,
        flying: true,
        items: SavedItems {
            inventory: vec![(5, stick.clone()), (20, stick.clone()), (36, stick.clone())],
            ender: vec![(1, stick)],
            selected: 4,
        },
        tags: vec!["red".to_owned()],
        post_effects: vec!["minecraft:blur".to_owned()],
        respawn: Some(home()),
        last_death: Some(died()),
        waypoint: WaypointIcon {
            style: "minecraft:bowtie".to_owned(),
            color: Some(0x12_34_56),
        },
        food: SavedFood {
            level: 7,
            saturation: 1.5,
            exhaustion: 2.25,
            timer: 3,
        },
        exposure: SavedExposure {
            air: -3,
            fire: 140,
            frozen: 12,
        },
        experience: Experience {
            level: 3,
            progress: 0.5,
            total: 34,
            enchantment_seed: -7,
        },
        shoulders: [None, Some(encode_to_vec(&parrot()))],
        attributes: vec![hearts()],
    };
    world.write_player(uuid, &data, 1).unwrap();
    let path = world.player_dat(uuid);
    let mut raw = read_gzip_nbt(&path).unwrap();
    raw.insert("Score", Nbt::Int(30));
    write_gzip_nbt(&path, &raw).unwrap();
    world.write_player(uuid, &data, 1).unwrap();
    assert_eq!(world.read_player(uuid, &table).unwrap(), Some(data));
    let raw = read_gzip_nbt(&path).unwrap();
    assert_eq!(raw.get("Air"), Some(&Nbt::Short(-3)));
    assert_eq!(raw.get("Fire"), Some(&Nbt::Short(140)));
    assert_eq!(raw.get("TicksFrozen"), Some(&Nbt::Int(12)));
    assert_eq!(raw.get("Score"), Some(&Nbt::Int(30)));
    assert_eq!(raw.get("XpSeed"), Some(&Nbt::Int(-7)));
    assert_eq!(raw.get("XpLevel"), Some(&Nbt::Int(3)));
    assert_eq!(raw.get("XpP"), Some(&Nbt::Float(0.5)));
    assert_eq!(raw.get("XpTotal"), Some(&Nbt::Int(34)));
    assert_shoulders(&raw);
}

#[cfg(unix)]
#[test]
fn a_player_file_is_synced_before_it_replaces_the_old_one() {
    let dir = tempfile::tempdir().unwrap();
    let world = WorldFolder::new(dir.path());
    let uuid = Uuid::from_u128(7);
    let file = NbtCompound::new()
        .with("Dimension", Nbt::String("minecraft:overworld".to_owned()))
        .with("Pos", list([1.5, 64.0, -2.0].map(Nbt::Double).to_vec()))
        .with("Rotation", list([90.0, 10.0].map(Nbt::Float).to_vec()))
        .with("playerGameType", Nbt::Int(0));
    let mut data = read(&file, &ItemTable::new([])).unwrap();
    world.write_player(uuid, &data, 1).unwrap();
    // Changed, or the file is not written again.
    data.health = 1.0;
    let _ = orewyn_storage::trace::take();
    world.write_player(uuid, &data, 1).unwrap();
    let path = world.player_dat(uuid);
    assert_eq!(
        orewyn_storage::trace::take(),
        crate::sync_tests::durable(&path)
    );
}
