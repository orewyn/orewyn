//! The fixture's blocks: the block state and block entity data of each.

use super::Era;
use super::item::{Item, items};

/// Every block, as the argument of `setblock` without the `minecraft:` prefix.
pub fn all(era: Era) -> Vec<String> {
    let mut out = containers(era);
    out.extend(entities(era));
    out.extend(renamed(era));
    out
}

fn shulker(era: Era) -> Item {
    let mut inner = Item::new("diamond", 3);
    inner.name = Some("Nested gem");
    let mut sword = Item::new("iron_sword", 1);
    sword.enchantments = vec![("unbreaking", 2)];
    sword.damage = Some(17);
    let mut shulker = Item::new("red_shulker_box", 1);
    shulker.name = Some("Box in a box");
    shulker.contents = vec![inner, sword];
    shulker.contents.push(Item::new(scute(era), 2));
    shulker
}

fn chest_items(era: Era) -> Vec<Item> {
    let mut sword = Item::new("diamond_sword", 1);
    sword.name = Some("Excalibur");
    sword.enchantments = vec![("sharpness", 5), ("unbreaking", 3)];
    let mut book = Item::new("enchanted_book", 1);
    book.stored = vec![("mending", 1)];
    let mut tunic = Item::new("leather_chestplate", 1);
    tunic.color = Some(3_361_970);
    let mut written = Item::new("written_book", 1);
    written.book = Some(["Title", "Author", "First page"]);
    vec![
        sword,
        book,
        shulker(era),
        tunic,
        Item::new(grass(era), 7),
        written,
    ]
}

fn containers(era: Era) -> Vec<String> {
    let mut potion = Item::new("splash_potion", 1);
    potion.potion = Some("strong_healing");
    let barrel = [Item::new(chain(era), 12), potion.clone()];
    let mut record = Item::new("music_disc_cat", 1);
    record.name = Some("Mixtape");
    let furnace = [Item::new("raw_iron", 5)];
    let mut written = Item::new("written_book", 1);
    written.book = Some(["On the lectern", "orewyn", "Read me"]);
    vec![
        format!(
            "chest[facing=south]{{Items:{}}}",
            items(era, &chest_items(era))
        ),
        format!(
            "barrel{{CustomName:{},Items:{}}}",
            era.text("Named barrel"),
            items(era, &barrel)
        ),
        format!(
            "blue_shulker_box{{Items:{}}}",
            items(era, &shulker(era).contents)
        ),
        format!(
            "brewing_stand[has_bottle_0=true]{{Items:{}}}",
            items(era, &[potion])
        ),
        format!(
            "jukebox[has_record=true]{{RecordItem:{}}}",
            record.snbt(era, None)
        ),
        format!("furnace{{Items:{}}}", items(era, &furnace)),
        format!(
            "lectern[has_book=true]{{Book:{},Page:0}}",
            written.snbt(era, None)
        ),
        format!(
            "hopper{{Items:{}}}",
            items(era, &[Item::new("oak_sign", 4)])
        ),
    ]
}

/// Signs, the spawner and the other blocks with entity data of their own.
fn entities(era: Era) -> Vec<String> {
    let lines = ["Hello", "from", "an old", "world"].map(|l| era.text(l));
    // Signs got two sides in 1.20.
    let sign = if era.since(1, 20, 0) {
        format!(
            "front_text:{{color:\"red\",has_glowing_text:1b,messages:[{}]}}",
            lines.join(",")
        )
    } else {
        let [a, b, c, d] = lines;
        format!("Color:\"red\",GlowingText:1b,Text1:{a},Text2:{b},Text3:{c},Text4:{d}")
    };
    let (banner, skull, hive) = if era.components() {
        (
            "patterns:[{pattern:\"minecraft:skull\",color:\"black\"},\
             {pattern:\"minecraft:stripe_top\",color:\"red\"}]",
            "profile:{name:\"orewyn\",id:[I;1,2,3,4],\
             properties:[{name:\"textures\",value:\"e30=\"}]}",
            "bees:[{entity_data:{id:\"minecraft:bee\"},ticks_in_hive:0,\
             min_ticks_in_hive:1000000}]",
        )
    } else {
        (
            "Patterns:[{Pattern:\"sku\",Color:15},{Pattern:\"ts\",Color:14}]",
            "SkullOwner:{Name:\"orewyn\",Id:[I;1,2,3,4],\
             Properties:{textures:[{Value:\"e30=\"}]}}",
            "Bees:[{EntityData:{id:\"minecraft:bee\"},TicksInHive:0,\
             MinOccupationTicks:1000000}]",
        )
    };
    let mut out = vec![
        format!("oak_sign[rotation=8]{{{sign}}}"),
        "spawner{SpawnData:{entity:{id:\"minecraft:zombie\"}},Delay:200s}".to_owned(),
        format!("white_banner{{{banner}}}"),
        format!("player_head{{{skull}}}"),
        format!("beehive[honey_level=3]{{{hive}}}"),
    ];
    // Decorated pots exist from 1.20 on without a feature flag.
    if era.since(1, 20, 0) {
        out.push(pot(era));
    }
    out
}

fn pot(era: Era) -> String {
    let [back, left, right, front] = [
        "angler_pottery_sherd",
        "brick",
        "skull_pottery_sherd",
        "brick",
    ]
    .map(|item| format!("\"minecraft:{item}\""));
    // ponytail: a list until 1.21, a map by side in 26.4; the release between
    // them that changed it matters only if one of those joins the old versions.
    let sherds = if era.since(26, 0, 0) {
        format!(
            "{{back:{{id:{back}}},left:{{id:{left}}},right:{{id:{right}}},front:{{id:{front}}}}}"
        )
    } else {
        format!("[{back},{left},{right},{front}]")
    };
    format!("decorated_pot{{sherds:{sherds}}}")
}

/// The plant that was `grass` until 1.20.3.
pub fn grass(era: Era) -> &'static str {
    if era.since(1, 20, 3) {
        "short_grass"
    } else {
        "grass"
    }
}

/// The block and item that was `chain` until 1.21.9.
pub fn chain(era: Era) -> &'static str {
    if era.since(1, 21, 9) {
        "iron_chain"
    } else {
        "chain"
    }
}

/// The item that was `scute` until 1.20.5.
pub fn scute(era: Era) -> &'static str {
    if era.components() {
        "turtle_scute"
    } else {
        "scute"
    }
}

/// Blocks whose names or states changed since 1.18. `grass_block` comes last:
/// the plant goes on top of it.
fn renamed(era: Era) -> Vec<String> {
    [
        "dirt_path",
        chain(era),
        "cobblestone_wall[north=low,up=true]",
        "water_cauldron[level=2]",
        "grass_block",
    ]
    .map(str::to_owned)
    .into()
}
