//! The horse of `test:herd`, which can breed with a donkey.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use orewyn::chunks::mobs::{MobAction, MobMind, MobSenses, MobWorld};

/// What the types that breed with a horse eat, the horse, and what cats, ocelots and wolves eat.
pub fn eats(kind: &str) -> Vec<String> {
    match kind {
        "cat" | "ocelot" => ["minecraft:cod", "minecraft:salmon"]
            .map(ToString::to_string)
            .to_vec(),
        "wolf" => Vec::from(["minecraft:beef".to_string()]),
        "axolotl" => Vec::from(["minecraft:tropical_fish_bucket".to_string()]),
        "sniffer" => Vec::from(["minecraft:torchflower_seeds".to_string()]),
        "horse" | "donkey" | "cow" | "sheep" => Vec::from(["minecraft:golden_carrot".to_string()]),
        _ => Vec::new(),
    }
}

/// Whom a horse in love names as its mate, and the type of their baby. It has a mule with a
/// donkey. A cow it names with no baby, a pair that the core must give none.
fn cross(senses: &MobSenses<'_>) -> (Option<u128>, Option<String>) {
    let mut loving = senses.near.iter().filter(|m| m.in_love);
    let Some(other) = loving.find(|m| senses.in_love && matches!(&*m.kind, "donkey" | "cow"))
    else {
        return (None, None);
    };
    let baby = (other.kind == "donkey").then(|| "minecraft:mule".to_string());
    (Some(other.id), baby)
}

/// A mount that breeds.
#[derive(Debug)]
pub struct Mare<M>(pub M);

impl<M: MobMind> MobMind for Mare<M> {
    fn tick(&mut self, senses: MobSenses<'_>, world: &mut dyn MobWorld) -> MobAction {
        let (mate, baby) = cross(&senses);
        MobAction {
            mate,
            baby,
            ..self.0.tick(senses, world)
        }
    }
}
