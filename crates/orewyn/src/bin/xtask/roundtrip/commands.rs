//! The console commands that build the reference world, each with a part of the answer
//! that shows it worked.

/// Items with the components that a player's things commonly carry.
const ITEMS: [&str; 8] = [
    "diamond_sword[damage=7,enchantments={sharpness:3},custom_name=\"Cutter\",lore=[\"old\"],repair_cost=3] 1",
    "potion[potion_contents={potion:\"minecraft:swiftness\"}] 1",
    "shulker_box[container=[{slot:0,item:{id:\"minecraft:apple\",count:3}}]] 1",
    "leather_helmet[dyed_color=255,unbreakable={}] 1",
    "firework_rocket[fireworks={flight_duration:2,explosions:[{shape:\"star\",colors:[I;16711680]}]}] 16",
    "bundle[bundle_contents=[{id:\"minecraft:stick\",count:2}]] 1",
    "written_book[written_book_content={title:\"Log\",author:\"Capture\",pages:[\"day one\"]}] 1",
    "stick[custom_data={orewyn:1b},item_model=\"minecraft:bone\",max_stack_size=16] 12",
];

/// Where the containers stand, and their slot count.
const CONTAINERS: [(&str, i32, usize); 5] = [
    ("chest", 1, 27),
    ("barrel", 3, 27),
    ("shulker_box", 5, 27),
    ("hopper", 7, 5),
    ("dispenser", 9, 9),
];

pub fn all() -> Vec<(String, &'static str)> {
    let mut out = Vec::new();
    // Ticks stop first, so that what is scheduled now stays pending in the save.
    out.push(("tick freeze".to_owned(), "frozen"));
    out.push(("time set 13000".to_owned(), "to 13000"));
    player(&mut out);
    containers(&mut out);
    entities(&mut out);
    ticks(&mut out);
    out
}

fn player(out: &mut Vec<(String, &'static str)>) {
    let slots = (0..ITEMS.len()).map(|i| format!("hotbar.{i}"));
    let other = [
        "inventory.0",
        "armor.head",
        "weapon.offhand",
        "enderchest.4",
    ];
    let items = ITEMS.iter().cycle();
    for (slot, item) in slots.chain(other.map(str::to_owned)).zip(items) {
        let item = if slot == "armor.head" { ITEMS[3] } else { item };
        let line = format!("item replace entity Capture {slot} with {item}");
        out.push((line, "Replaced "));
    }
}

fn containers(out: &mut Vec<(String, &'static str)>) {
    for (block, x, slots) in CONTAINERS {
        out.push((format!("setblock {x} -60 1 {block}"), "Changed the block"));
        for (i, item) in ITEMS.iter().enumerate().take(slots) {
            let line = format!("item replace block {x} -60 1 container.{i} with {item}");
            out.push((line, "Replaced "));
        }
    }
    out.push(("setblock 11 -60 1 furnace".to_owned(), "Changed the block"));
    for (slot, item) in [(0, "raw_iron 5"), (1, "coal 3"), (2, "iron_ingot 2")] {
        let line = format!("item replace block 11 -60 1 container.{slot} with {item}");
        out.push((line, "Replaced "));
    }
}

fn entities(out: &mut Vec<(String, &'static str)>) {
    let item = "{id:\"minecraft:diamond_sword\",count:1,components:{\"minecraft:damage\":5}}";
    for line in [
        format!("summon item 2 -60 5 {{Item:{item},PickupDelay:32767,Age:-32768}}"),
        format!("summon armor_stand 6 -60 5 {{equipment:{{mainhand:{item}}}}}"),
        format!("summon item_frame 10 -59 5 {{Facing:1b,Fixed:1b,Item:{item}}}"),
    ] {
        out.push((line, "Summoned new"));
    }
}

/// Sand and water over air: both have a tick scheduled and neither has run it.
fn ticks(out: &mut Vec<(String, &'static str)>) {
    for line in ["setblock 2 -56 12 sand", "setblock 12 -60 12 water"] {
        out.push((line.to_owned(), "Changed the block"));
    }
}
