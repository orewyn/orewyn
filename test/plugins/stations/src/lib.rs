//! The test plugin of claimed stations: cobblestone smelts into diamonds, a diamond brews
//! water buckets into lava buckets, and an enchanting table offers a stick a blaze rod or an
//! enchanted sword.
#![no_std]

use orewyn::blocks::{Brewed, EnchantOffer, Level, Smelted};
use orewyn::chunks::tag::{Compound, Tag};
use orewyn::prelude::*;
use orewyn::recipe::Cooker;

#[orewyn::plugin(id = "test:stations")]
#[derive(Default)]
struct Stations;

/// An iron sword with Sharpness III.
fn sword() -> Item {
    let mut levels = Compound::new();
    levels.insert("minecraft:sharpness".into(), Tag::Int(3));
    Item::new("minecraft:iron_sword").component("minecraft:enchantments", Tag::Compound(levels))
}

#[orewyn::handlers(id = "test:stations")]
impl Stations {
    #[orewyn::smelt]
    fn smelt(
        &mut self,
        ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        input: &Item,
    ) -> Option<Smelted> {
        if input.id() == "minecraft:cobblestone" {
            return Some(Smelted {
                becomes: Item::new("minecraft:diamond"),
                time: 100,
                experience: 2.0,
            });
        }
        // What `test:recipes` added for a furnace (dirt) and for a campfire (stick).
        if !matches!(input.id(), "minecraft:dirt" | "minecraft:stick") {
            return None;
        }
        [Cooker::Furnace, Cooker::Campfire]
            .into_iter()
            .find_map(|cooker| ctx.cooking_recipe(cooker, input.id()).ok().flatten())
    }

    #[orewyn::brew]
    fn brew(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        ingredient: &Item,
        bottles: &[Option<Item>; 3],
    ) -> Option<Brewed> {
        let rod = |bottle: &Option<Item>| {
            let water = bottle
                .as_ref()
                .is_some_and(|b| b.id() == "minecraft:water_bucket");
            water.then(|| Item::new("minecraft:lava_bucket"))
        };
        let brewed = Brewed {
            bottles: core::array::from_fn(|i| bottles.get(i).and_then(rod)),
            time: 60,
        };
        let changes = brewed.bottles.iter().any(Option::is_some);
        (ingredient.id() == "minecraft:diamond" && changes).then_some(brewed)
    }

    #[orewyn::enchant_offers]
    fn offers(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        _player: PlayerHandle,
        item: &Item,
        _seed: u32,
    ) -> [Option<EnchantOffer>; 3] {
        if item.id() != "minecraft:stick" {
            return [None, None, None];
        }
        let cheap = EnchantOffer {
            needs: 1,
            levels: 1,
            lapis: 1,
            becomes: Item::new("minecraft:blaze_rod"),
        };
        let dear = EnchantOffer {
            needs: 10,
            levels: 7,
            lapis: 3,
            becomes: sword(),
        };
        [Some(cheap), None, Some(dear)]
    }
}
