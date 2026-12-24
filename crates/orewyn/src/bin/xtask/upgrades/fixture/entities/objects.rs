//! Entities that are not mobs: stands, frames, vehicles, projectiles and displays.

use super::super::Era;
use super::super::item::{Item, items};
use super::{Summon, gear};

pub fn all(era: Era) -> Vec<Summon> {
    let mut out = hanging(era);
    out.extend(vehicles(era));
    out.extend(projectiles(era));
    out.extend(others(era));
    out
}

fn item_entity(item: &Item, era: Era) -> Summon {
    let item = item.snbt(era, None);
    Summon::still(
        "item",
        &format!("Item:{item},Age:-32768s,PickupDelay:32767s"),
    )
}

fn hanging(era: Era) -> Vec<Summon> {
    let pose = "Pose:{Head:[10.0f,0.0f,0.0f],LeftArm:[0.0f,20.0f,0.0f]},ShowArms:1b,\
                Small:1b,DisabledSlots:4096,Rotation:[45.0f,0.0f]";
    let stand = format!("{},{pose},{}", gear::worn(era), gear::name(era, "Stan"));
    let painting = if era.since(1, 19, 0) {
        "variant:\"minecraft:kebab\",facing:0b"
    } else {
        "Motive:\"minecraft:kebab\",Facing:0b"
    };
    let mut map = Item::new("filled_map", 1);
    map.name = Some("A map");
    let mut out = vec![
        Summon::still("armor_stand", &stand),
        Summon::still("painting", painting).with_block("stone", -1),
    ];
    let frames = [("item_frame", gear::sword()), ("item_frame", map)];
    let glow = ("glow_item_frame", gear::shulker());
    for (id, item) in frames.into_iter().chain([glow]) {
        let extra = format!(
            "Facing:3b,Item:{},ItemRotation:2b,ItemDropChance:0.5f",
            item.snbt(era, None)
        );
        out.push(Summon::still(id, &extra).with_block("stone", -1));
    }
    let mut chain = Item::new(
        if era.since(1, 21, 9) {
            "iron_chain"
        } else {
            "chain"
        },
        5,
    );
    chain.name = Some("Links");
    let scute = if era.components() {
        "turtle_scute"
    } else {
        "scute"
    };
    let grass = Item::new(super::super::blocks::grass(era), 2);
    for item in [
        gear::sword(),
        gear::shulker(),
        gear::potion("lingering_potion"),
        chain,
        Item::new(scute, 2),
        grass,
    ] {
        out.push(item_entity(&item, era));
    }
    out
}

fn boats(era: Era) -> Vec<Summon> {
    let chest = items(era, &[gear::sword(), Item::new("apple", 2)]);
    let mut out = Vec::new();
    if era.since(1, 21, 2) {
        out.push(Summon::still("birch_boat", ""));
        out.push(Summon::still("bamboo_raft", ""));
        out.push(Summon::still("oak_chest_boat", &format!("Items:{chest}")));
    } else {
        out.push(Summon::still("boat", "Type:\"birch\""));
        out.push(Summon::still("boat", "Type:\"oak\""));
        if era.since(1, 19, 0) {
            out.push(Summon::still(
                "chest_boat",
                &format!("Type:\"spruce\",Items:{chest}"),
            ));
        }
    }
    out
}

fn vehicles(era: Era) -> Vec<Summon> {
    let chest = items(era, &[gear::sword(), gear::shulker()]);
    let fuse = if era.since(1, 21, 5) {
        "fuse"
    } else {
        "TNTFuse"
    };
    let spawner = format!(
        "Delay:20000s,SpawnData:{{entity:{{id:\"minecraft:husk\",{}}}}},\
         SpawnPotentials:[{{weight:2,data:{{entity:{{id:\"minecraft:cow\"}}}}}}]",
        gear::name(era, "Spawned")
    );
    let display = format!(
        "CustomDisplayTile:1b,DisplayOffset:4,DisplayState:{}",
        gear::state(era, "cobblestone_wall", Some(("up", "true")))
    );
    let mut out = boats(era);
    out.extend([
        Summon::still("minecart", &display),
        Summon::still("chest_minecart", &format!("Items:{chest}")),
        Summon::still("hopper_minecart", &format!("Items:{chest},Enabled:0b")),
        Summon::still("spawner_minecart", &spawner),
        Summon::still("tnt_minecart", &format!("{fuse}:-1")),
        Summon::still("furnace_minecart", "Fuel:0s,PushX:0.0d,PushZ:0.0d"),
        Summon::still("command_block_minecart", "Command:\"say hi\""),
    ]);
    out
}

fn arrows(era: Era) -> Vec<Summon> {
    let still = "pickup:1b,damage:3.0d";
    if !era.components() {
        let effects = if era.since(1, 20, 2) {
            "custom_potion_effects:[{id:\"minecraft:speed\",amplifier:1b,duration:600}]"
        } else {
            "CustomPotionEffects:[{Id:1b,Amplifier:1b,Duration:600}]"
        };
        let trident = gear::sword()
            .snbt(era, None)
            .replace("diamond_sword", "trident");
        return vec![
            Summon::still("arrow", still),
            Summon::still(
                "arrow",
                &format!("{still},Potion:\"minecraft:strong_poison\",Color:255,{effects}"),
            ),
            Summon::still("spectral_arrow", still),
            Summon::still("trident", &format!("{still},Trident:{trident}")),
        ];
    }
    let item = |item: &Item| format!("{still},item:{}", item.snbt(era, None));
    vec![
        Summon::still("arrow", still),
        Summon::still("arrow", &item(&gear::potion("tipped_arrow"))),
        Summon::still("spectral_arrow", still),
        Summon::still("trident", &item(&Item::new("trident", 1))),
    ]
}

fn projectiles(era: Era) -> Vec<Summon> {
    let thrown = |id, item: &Item| Summon::still(id, &format!("Item:{}", item.snbt(era, None)));
    let (splash, lingering) = if era.since(1, 21, 5) {
        ("splash_potion", "lingering_potion")
    } else {
        ("potion", "potion")
    };
    let mut out = arrows(era);
    out.extend([
        thrown(splash, &gear::potion("splash_potion")),
        thrown(lingering, &gear::potion("lingering_potion")),
        thrown("snowball", &Item::new("snowball", 1)),
        thrown("ender_pearl", &Item::new("ender_pearl", 1)),
        thrown("experience_bottle", &Item::new("experience_bottle", 1)),
        Summon::still(
            "firework_rocket",
            &format!(
                "LifeTime:2000000000,FireworksItem:{}",
                Item::new("firework_rocket", 1).snbt(era, None)
            ),
        ),
    ]);
    out
}

fn others(era: Era) -> Vec<Summon> {
    let chest = items(era, &[gear::sword()]);
    // With an `id` vanilla upgrades the block entity data; without one it does not.
    let falling = |id: &str| {
        format!(
            "Time:-2000000,DropItem:0b,BlockState:{},TileEntityData:{{{id}Items:{chest}}}",
            gear::state(era, "chest", Some(("facing", "north")))
        )
    };
    let beam = if era.components() {
        "beam_target:[I;1,120,2]"
    } else {
        "BeamTarget:{X:1,Y:120,Z:2}"
    };
    let fuse = if era.since(1, 20, 3) { "fuse" } else { "Fuse" };
    let tnt = if era.since(1, 20, 3) {
        format!(
            "{fuse}:32000s,block_state:{}",
            gear::state(era, "tnt", None)
        )
    } else {
        format!("{fuse}:32000s")
    };
    vec![
        Summon::still("falling_block", &falling("")),
        Summon::still("falling_block", &falling("id:\"minecraft:chest\",")),
        Summon::still("tnt", &tnt),
        Summon::still("end_crystal", &format!("ShowBottom:0b,{beam}")),
        Summon::still("experience_orb", "Value:7s,Age:-32768s"),
        Summon::still("marker", "data:{any:1b}"),
    ]
}
