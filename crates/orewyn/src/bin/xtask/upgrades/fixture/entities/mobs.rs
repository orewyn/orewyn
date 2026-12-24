//! Mobs: equipment, attributes, effects, saddles, inventories, trades, variants,
//! saved positions and passengers.

use super::super::Era;
use super::super::item::{Item, items};
use super::{MOB, Summon, gear};

pub fn all(era: Era) -> Vec<Summon> {
    let mut out = dressed(era);
    out.extend(mounts(era));
    out.extend(traders(era));
    out.extend(variants(era));
    out.extend(positions(era));
    out
}

fn dressed(era: Era) -> Vec<Summon> {
    let worn = gear::worn(era);
    let extra = format!(
        "{worn},{},{},{},CanPickUpLoot:1b,Health:30.0f",
        gear::attributes(era),
        gear::effects(era),
        gear::name(era, "Bob")
    );
    let jockey = format!("Passengers:[{{id:\"minecraft:husk\",IsBaby:1b,{MOB},{worn}}}]");
    vec![
        Summon::mob("husk", &extra),
        Summon::mob("wither_skeleton", &worn),
        Summon::mob("chicken", &jockey),
        Summon::mob("cow", gear::leash(era)).with_block("oak_fence", -1),
        Summon::mob("sheep", &format!("Color:3b,{}", gear::name(era, "Dolly"))),
        Summon::mob("creeper", "powered:1b,ExplosionRadius:5b,Fuse:40s"),
        Summon::mob(
            "enderman",
            &format!(
                "carriedBlockState:{}",
                gear::state(era, "grass_block", None)
            ),
        ),
        Summon::mob(
            "zombie_villager",
            "VillagerData:{type:\"minecraft:snow\",\
             profession:\"minecraft:librarian\",level:3}",
        ),
        Summon::mob("slime", "Size:2"),
        Summon::mob("iron_golem", "PlayerCreated:1b"),
        Summon::mob("snow_golem", "Pumpkin:0b"),
        // Armadillos exist from 1.20.5 on; a rabbit stands in before.
        Summon::mob(
            if era.components() {
                "armadillo"
            } else {
                "rabbit"
            },
            "",
        ),
    ]
}

/// The saddle and body armor of a mount.
fn tack(era: Era, saddle_key: &str, body: Option<(&str, &'static str)>) -> String {
    let saddle = Item::new("saddle", 1).snbt(era, None);
    let armor = body.map(|(old_key, id)| (old_key, Item::new(id, 1).snbt(era, None)));
    if era.since(1, 21, 5) {
        let body = armor.map_or(String::new(), |(_, a)| format!(",body:{a}"));
        return format!("equipment:{{saddle:{saddle}{body}}}");
    }
    let body = armor.map_or(String::new(), |(old_key, a)| {
        let key = if era.components() {
            "body_armor_item"
        } else {
            old_key
        };
        format!(",{key}:{a}")
    });
    format!("{saddle_key}:{saddle}{body}")
}

fn mounts(era: Era) -> Vec<Summon> {
    let chest = items(
        era,
        &[gear::sword(), gear::shulker(), Item::new("apple", 5)],
    )
    .replace("Slot:0b", "Slot:2b")
    .replace("Slot:1b", "Slot:3b")
    .replace(
        "{Slot:2b,id:\"minecraft:apple\"",
        "{Slot:4b,id:\"minecraft:apple\"",
    );
    let pig = if era.since(1, 21, 5) {
        format!(
            "equipment:{{saddle:{}}}",
            Item::new("saddle", 1).snbt(era, None)
        )
    } else {
        "Saddle:1b".to_owned()
    };
    let horse = tack(
        era,
        "SaddleItem",
        Some(("ArmorItem", "diamond_horse_armor")),
    );
    let donkey = format!(
        "Tame:1b,ChestedHorse:1b,Items:{chest},{}",
        tack(era, "SaddleItem", None)
    );
    let carpet = Item::new("red_carpet", 1).snbt(era, None);
    let decor = if era.since(1, 21, 5) {
        format!("equipment:{{body:{carpet}}}")
    } else if era.components() {
        format!("body_armor_item:{carpet}")
    } else {
        format!("DecorItem:{carpet}")
    };
    let llama = format!("Tame:1b,ChestedHorse:1b,Strength:3,Variant:2,{decor}");
    vec![
        Summon::mob(
            "horse",
            &format!("Tame:1b,Variant:1029,{horse},{}", gear::attributes(era)),
        ),
        Summon::mob(
            "skeleton_horse",
            &format!("Tame:1b,{}", tack(era, "SaddleItem", None)),
        ),
        Summon::mob("donkey", &donkey),
        Summon::mob("mule", &donkey),
        Summon::mob("llama", &llama),
        Summon::mob("pig", &pig),
        Summon::mob("strider", &pig),
    ]
}

fn offers(era: Era) -> String {
    let emerald = Item::new("emerald", 4).snbt(era, None);
    let book = Item::new("book", 1).snbt(era, None);
    let sword = gear::sword().snbt(era, None);
    let grass = Item::new(super::super::blocks::grass(era), 3).snbt(era, None);
    format!(
        "Offers:{{Recipes:[{{buy:{emerald},buyB:{book},sell:{sword},maxUses:12,uses:2,\
         xp:5,priceMultiplier:0.05f,specialPrice:1,demand:3,rewardExp:1b}},\
         {{buy:{emerald},sell:{grass},maxUses:4}}]}}"
    )
}

fn traders(era: Era) -> Vec<Summon> {
    let inventory = format!(
        "Inventory:[{},{}]",
        Item::new("bread", 3).snbt(era, None),
        Item::new("wheat_seeds", 2).snbt(era, None)
    );
    let villager = format!(
        "VillagerData:{{type:\"minecraft:desert\",profession:\"minecraft:farmer\",level:4}},\
         Xp:70,FoodLevel:3b,{},{inventory},{}",
        offers(era),
        gear::name(era, "Trader Joe")
    );
    let mut out = vec![
        Summon::mob("villager", &villager),
        Summon::mob(
            "wandering_trader",
            &format!("{},DespawnDelay:999999,{inventory}", offers(era)),
        ),
        Summon::mob(
            "piglin",
            &format!("IsImmuneToZombification:1b,{inventory},{}", gear::worn(era)),
        ),
    ];
    if era.since(1, 19, 0) {
        out.push(Summon::mob("allay", &inventory));
    }
    out
}

fn variants(era: Era) -> Vec<Summon> {
    let cat = if era.since(1, 19, 0) {
        "variant:\"minecraft:siamese\""
    } else {
        "CatType:4"
    };
    let owner = "Owner:[I;1,2,3,4],Sitting:1b,CollarColor:3b";
    let mut out = vec![
        Summon::mob("cat", &format!("{cat},{owner}")),
        Summon::mob("wolf", &format!("{owner},{}", gear::leash(era))).with_block("oak_fence", -1),
        Summon::mob("parrot", "Variant:3,Owner:[I;1,2,3,4]"),
        Summon::mob("axolotl", "Variant:2,FromBucket:1b"),
        Summon::mob("salmon", "FromBucket:1b"),
        Summon::mob("tropical_fish", "Variant:117506305,FromBucket:1b"),
        Summon::mob("pufferfish", "PuffState:2"),
        Summon::mob("fox", "Type:\"snow\",Sleeping:1b"),
        Summon::mob("mooshroom", "Type:\"brown\""),
        Summon::mob("panda", "MainGene:\"lazy\",HiddenGene:\"weak\""),
        Summon::mob("goat", "IsScreamingGoat:1b"),
    ];
    if era.since(1, 19, 0) {
        out.push(Summon::mob("frog", "variant:\"minecraft:warm\""));
        out.push(Summon::mob("tadpole", "Age:5"));
    }
    out
}

/// Mobs that save block positions, which became int arrays in 1.20.5.
fn positions(era: Era) -> Vec<Summon> {
    let pos = |old: &str, new: &str| {
        if era.components() {
            format!("{new}:[I;1,120,2]")
        } else {
            format!("{old}:{{X:1,Y:120,Z:2}}")
        }
    };
    let bee = format!(
        "{},{}",
        pos("HivePos", "hive_pos"),
        pos("FlowerPos", "flower_pos")
    );
    vec![
        Summon::mob("bee", &bee),
        Summon::mob(
            "pillager",
            &format!(
                "{},Patrolling:1b,PatrolLeader:1b",
                pos("PatrolTarget", "patrol_target")
            ),
        ),
        Summon::mob("vex", "BoundX:1,BoundY:120,BoundZ:2,LifeTicks:999999"),
        Summon::mob("turtle", "HomePosX:1,HomePosY:120,HomePosZ:2,HasEgg:1b"),
        Summon::mob("dolphin", "TreasurePosX:1,TreasurePosY:120,TreasurePosZ:2"),
        Summon::mob("phantom", "AX:1,AY:120,AZ:2,Size:1"),
        Summon::mob("shulker", "Color:4b,Peek:0b"),
    ]
}
