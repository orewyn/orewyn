//! Area effect clouds and display entities.

use super::super::Era;
use super::{Summon, gear};

pub fn all(era: Era) -> Vec<Summon> {
    let mut out = clouds(era);
    if era.since(1, 19, 4) {
        out.extend(displays(era));
    }
    out
}

fn clouds(era: Era) -> Vec<Summon> {
    let base = "Duration:2000000000,Radius:2.0f,RadiusPerTick:0.0f,WaitTime:10";
    let particles: [&str; 3] = if era.components() {
        [
            "{type:\"minecraft:entity_effect\",color:-16776961}",
            "{type:\"minecraft:block\",block_state:\"minecraft:stone\"}",
            "{type:\"minecraft:item\",item:\"minecraft:apple\"}",
        ]
    } else {
        [
            "\"minecraft:dust 1.0 0.0 0.0 1.0\"",
            "\"minecraft:block minecraft:stone\"",
            "\"minecraft:item minecraft:apple\"",
        ]
    };
    let potion = if era.components() {
        "potion_contents:{potion:\"minecraft:strong_poison\",custom_color:255}"
    } else if era.since(1, 20, 2) {
        "Potion:\"minecraft:strong_poison\",Color:255,\
         effects:[{id:\"minecraft:speed\",amplifier:1b,duration:600}]"
    } else {
        "Potion:\"minecraft:strong_poison\",Color:255,\
         Effects:[{Id:1b,Amplifier:1b,Duration:600}]"
    };
    let key = if era.since(1, 21, 5) {
        "custom_particle"
    } else {
        "Particle"
    };
    particles
        .iter()
        .enumerate()
        .map(|(i, particle)| {
            let potion = if i == 0 { potion } else { "Age:0" };
            Summon::still(
                "area_effect_cloud",
                &format!("{base},{key}:{particle},{potion}"),
            )
        })
        .collect()
}

fn displays(era: Era) -> Vec<Summon> {
    let block = format!(
        "block_state:{},brightness:{{sky:15,block:3}},view_range:2.0f",
        gear::state(era, "oak_stairs", Some(("facing", "east")))
    );
    let item = format!(
        "item:{},item_display:\"ground\",billboard:\"center\"",
        gear::sword().snbt(era, None)
    );
    let text = format!("text:{},line_width:50,see_through:1b", era.text("Floating"));
    vec![
        Summon::still("block_display", &block),
        Summon::still("item_display", &item),
        Summon::still("text_display", &text),
        Summon::still("interaction", "width:1.0f,height:1.0f,response:1b"),
    ]
}
