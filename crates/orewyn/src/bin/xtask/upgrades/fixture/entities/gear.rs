//! What entities wear, carry and are given, in the syntax of each era.

use super::super::Era;
use super::super::item::Item;

pub fn sword() -> Item {
    let mut sword = Item::new("diamond_sword", 1);
    sword.name = Some("Excalibur");
    sword.enchantments = vec![("sharpness", 5), ("unbreaking", 3)];
    sword.damage = Some(12);
    sword
}

fn dyed(id: &'static str) -> Item {
    let mut item = Item::new(id, 1);
    item.color = Some(3_361_970);
    item
}

pub fn potion(id: &'static str) -> Item {
    let mut item = Item::new(id, 1);
    item.potion = Some("strong_healing");
    item
}

fn book() -> Item {
    let mut item = Item::new("written_book", 1);
    item.book = Some(["Title", "Author", "First page"]);
    item
}

pub fn shulker() -> Item {
    let mut item = Item::new("shulker_box", 1);
    item.contents = vec![sword(), book()];
    item
}

/// Full armor and both hands, with drop chances: feet to head, then main and off hand.
pub fn worn(era: Era) -> String {
    let armor = [
        dyed("leather_boots"),
        Item::new("iron_leggings", 1),
        dyed("leather_chestplate"),
        Item::new("golden_helmet", 1),
    ];
    let hands = [sword(), shulker()];
    if era.since(1, 21, 5) {
        let slots = ["feet", "legs", "chest", "head", "mainhand", "offhand"];
        let worn: Vec<String> = slots
            .iter()
            .zip(armor.iter().chain(&hands))
            .map(|(slot, item)| format!("{slot}:{}", item.snbt(era, None)))
            .collect();
        return format!(
            "equipment:{{{}}},drop_chances:{{feet:0.5f,head:2.0f,mainhand:0.0f}}",
            worn.join(",")
        );
    }
    let list = |items: &[Item]| {
        let all: Vec<String> = items.iter().map(|i| i.snbt(era, None)).collect();
        all.join(",")
    };
    format!(
        "ArmorItems:[{}],HandItems:[{}],ArmorDropChances:[0.5f,0.085f,0.085f,2.0f],\
         HandDropChances:[0.0f,0.085f]",
        list(&armor),
        list(&hands)
    )
}

/// Attributes with a modifier.
pub fn attributes(era: Era) -> String {
    if !era.components() {
        return "Attributes:[{Name:\"minecraft:generic.max_health\",Base:40.0d,Modifiers:\
             [{Name:\"bonus\",Amount:2.0d,Operation:0,UUID:[I;1,2,3,4]}]},\
             {Name:\"minecraft:generic.follow_range\",Base:32.0d},\
             {Name:\"minecraft:generic.movement_speed\",Base:0.25d,Modifiers:\
             [{Name:\"Random spawn bonus\",Amount:0.05d,Operation:1,UUID:[I;5,6,7,8]}]}]"
            .to_owned();
    }
    let (prefix, modifier) = if era.since(1, 21, 0) {
        ("", "id:\"minecraft:bonus\"")
    } else {
        ("generic.", "uuid:[I;1,2,3,4],name:\"bonus\"")
    };
    // The `generic.` prefix went in 1.21.2.
    let prefix = if era.since(1, 21, 0) && !era.since(1, 21, 2) {
        "generic."
    } else {
        prefix
    };
    format!(
        "attributes:[{{id:\"minecraft:{prefix}max_health\",base:40.0d,modifiers:\
         [{{{modifier},amount:2.0d,operation:\"add_value\"}}]}},\
         {{id:\"minecraft:{prefix}follow_range\",base:32.0d}}]"
    )
}

/// Speed and poison, one hidden.
pub fn effects(era: Era) -> &'static str {
    if era.since(1, 20, 2) {
        "active_effects:[{id:\"minecraft:speed\",amplifier:1b,duration:999999},\
         {id:\"minecraft:poison\",amplifier:0b,duration:999999,show_particles:0b}]"
    } else {
        "ActiveEffects:[{Id:1b,Amplifier:1b,Duration:999999},\
         {Id:19b,Amplifier:0b,Duration:999999,ShowParticles:0b}]"
    }
}

pub fn name(era: Era, name: &str) -> String {
    format!("CustomName:{},CustomNameVisible:1b", era.text(name))
}

/// A leash to the fence north of the spot.
pub fn leash(era: Era) -> &'static str {
    if era.components() {
        "leash:[I;{x},{y},{fence}]"
    } else {
        "Leash:{X:{x},Y:{y},Z:{fence}}"
    }
}

/// A block state.
pub fn state(era: Era, name: &str, property: Option<(&str, &str)>) -> String {
    let (id, properties) = if era.since(26, 0, 0) {
        ("id", "properties")
    } else {
        ("Name", "Properties")
    };
    // ponytail: the release that renamed the fields is after every old version but
    // the previous one; if a 26.x release before it joins them, split here.
    let property = property.map_or(String::new(), |(k, v)| {
        format!(",{properties}:{{{k}:\"{v}\"}}")
    });
    format!("{{{id}:\"minecraft:{name}\"{property}}}")
}
