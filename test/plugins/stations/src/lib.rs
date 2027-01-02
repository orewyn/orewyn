//! The test plugin of claimed stations: cobblestone smelts into diamonds, a diamond brews
//! water buckets into lava buckets, an enchanting table offers a stick a blaze rod or an
//! enchanted sword, a smithing table makes a blaze rod of a stick and a diamond, an anvil of a
//! stick and a diamond or an emerald, a grindstone an emerald of an iron sword, a loom names a
//! banner after the pattern, a cartography table scales, copies or locks, a beacon gives
//! luck by its layers and a conduit slow falling. A grid of paper and a named item makes an
//! emerald of that name and keeps the item, as no recipe does.
#![no_std]

use orewyn::blocks::{
    Beacon, Brewed, Charted, EnchantOffer, Forged, Forging, Gift, Ground, Level, Nearby, Smelted,
};
use orewyn::chunks::tag::{Compound, Tag};
use orewyn::prelude::*;
use orewyn::recipe::{Cooker, Crafted};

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
        // `test:recipes` added dirt and stick; `test:cooking-recipes` turns on raw iron.
        let asks = ["minecraft:dirt", "minecraft:stick", "minecraft:raw_iron"];
        if !asks.contains(&input.id()) {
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

    #[orewyn::craft]
    fn craft(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        grid: &[Option<Item>],
    ) -> Option<Crafted> {
        let (cell, item, name) = (0..).zip(grid).find_map(|(cell, item)| {
            let item = item.as_ref()?;
            Some((cell, item, item.get("minecraft:custom_name")?))
        })?;
        let mut remainders = [(cell, item.clone())].to_vec();
        // An answer that would leave an item where none was is refused.
        if name == &Tag::String("Cheat".into()) {
            let empty = (0..).zip(grid).find(|(_, item)| item.is_none())?.0;
            remainders.push((empty, item.clone()));
        }
        Some(Crafted {
            becomes: Item::new("minecraft:emerald")
                .component("minecraft:custom_name", name.clone()),
            remainders,
        })
    }

    #[orewyn::smith]
    fn smith(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        items: &[Option<Item>; 3],
    ) -> Option<Item> {
        let id = |i: usize| items.get(i).and_then(Option::as_ref).map(Item::id);
        let made = id(0) == Some("minecraft:stick") && id(1) == Some("minecraft:diamond");
        made.then(|| Item::new("minecraft:blaze_rod"))
    }

    /// Two diamonds and three levels make a named blaze rod; an emerald is kept.
    #[orewyn::forge]
    fn forge(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        on: &Forging,
    ) -> Option<Forged> {
        let (levels, used) = match on.addition.as_ref()?.id() {
            "minecraft:diamond" => (3, 2),
            "minecraft:emerald" => (1, 0),
            _ => return None,
        };
        let rod = Item::new("minecraft:blaze_rod");
        let becomes = if on.name.is_empty() {
            rod
        } else {
            rod.component("minecraft:custom_name", Tag::String(on.name.clone()))
        };
        (on.input.id() == "minecraft:stick").then_some(Forged {
            becomes,
            levels,
            used,
        })
    }

    /// An iron sword alone makes an emerald and seven points; a golden one makes the call
    /// fail.
    #[orewyn::grind]
    fn grind(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        items: &[Option<Item>; 2],
    ) -> Option<Ground> {
        let [Some(top), None] = items else {
            return None;
        };
        assert!(top.id() != "minecraft:golden_sword", "no golden swords");
        (top.id() == "minecraft:iron_sword").then(|| Ground {
            becomes: Item::new("minecraft:emerald"),
            experience: 7,
        })
    }

    /// The banner gets the name of the chosen pattern.
    #[orewyn::weave]
    fn weave(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        items: &[Option<Item>; 3],
        pattern: &str,
    ) -> Option<Item> {
        let banner = items.first()?.as_ref()?;
        let name = Tag::String(pattern.into());
        Some(Item::new(banner.id()).component("minecraft:custom_name", name))
    }

    /// Paper scales, an empty map copies and a glass pane locks.
    #[orewyn::chart]
    fn chart(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        items: &[Option<Item>; 2],
    ) -> Option<Charted> {
        match items.get(1)?.as_ref()?.id() {
            "minecraft:paper" => Some(Charted::Scale),
            "minecraft:map" => Some(Charted::Copy),
            "minecraft:glass_pane" => Some(Charted::Lock),
            _ => None,
        }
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

    #[orewyn::beacon]
    fn beacon(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        beacon: &Beacon,
        near: &[Nearby],
    ) -> Vec<Gift> {
        // The paid power shows in the level of the gift.
        let paid = u8::from(beacon.primary.as_deref() == Some("speed"));
        let amplifier = beacon.layers + paid * 10;
        near.iter()
            .flat_map(|n| {
                [
                    // No such effect: this gift is dropped, and the next one is given.
                    Gift::new(n.player, "nonsense", 0, 200),
                    Gift::new(n.player, "minecraft:luck", amplifier, 200),
                ]
            })
            .collect()
    }

    #[orewyn::conduit]
    fn conduit(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut Level<'_>,
        _at: BlockPos,
        frame: u8,
        near: &[Nearby],
    ) -> Vec<Gift> {
        near.iter()
            .map(|n| {
                Gift::new(
                    n.player,
                    "slow_falling",
                    u8::from(n.wet),
                    i32::from(frame) * 10,
                )
            })
            .collect()
    }
}
