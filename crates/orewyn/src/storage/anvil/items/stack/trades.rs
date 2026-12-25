//! The trade of a villager in vanilla's NBT: `VillagerData`, `Xp` and `Offers`.

use super::{int, read_stack};
use crate::model::item::{ItemStack, ItemTable, Merchant, Offer, TradeFormat};
use crate::storage::anvil::items::VanillaContainers;
use crate::wire::{Nbt, NbtCompound, NbtList, encode_to_vec};

const DATA: &str = "VillagerData";
const OFFERS: &str = "Offers";
const RECIPES: &str = "Recipes";
const XP: &str = "Xp";

impl TradeFormat for VanillaContainers {
    fn merchant(&self, table: &ItemTable, mut nbt: &[u8]) -> Option<Merchant> {
        read(table, &NbtCompound::decode_stored(&mut nbt).ok()?)
    }

    fn with_merchant(&self, mut nbt: &[u8], merchant: &Merchant) -> Vec<u8> {
        let mut entity = NbtCompound::decode_stored(&mut nbt).unwrap_or_default();
        write(&mut entity, merchant);
        encode_to_vec(&entity)
    }
}

fn read(table: &ItemTable, entity: &NbtCompound) -> Option<Merchant> {
    let data = entity.get(DATA)?.as_compound()?;
    let name = |key, or: &str| data.get(key).and_then(Nbt::as_str).unwrap_or(or).to_owned();
    let offers = match entity.get(OFFERS).and_then(Nbt::as_compound) {
        Some(offers) => Some(
            recipes(offers)
                .iter()
                .map(|r| offer(table, r.as_compound()?))
                .collect::<Option<Vec<_>>>()?,
        ),
        None => None,
    };
    Some(Merchant {
        profession: name("profession", "minecraft:none"),
        villager_type: name("type", "minecraft:plains"),
        level: u32::try_from(int(data.get("level")).unwrap_or(1).clamp(1, 5)).unwrap_or(1),
        xp: int(entity.get(XP))
            .and_then(|n| i32::try_from(n).ok())
            .unwrap_or(0),
        offers,
    })
}

fn recipes(offers: &NbtCompound) -> &[Nbt] {
    match offers.get(RECIPES) {
        Some(Nbt::List(list)) => list.items(),
        _ => &[],
    }
}

fn offer(table: &ItemTable, c: &NbtCompound) -> Option<Offer> {
    let stack = |key| read_stack(table, c.get(key)?.as_compound()?);
    let number = |key, or| {
        int(c.get(key))
            .and_then(|n| i32::try_from(n).ok())
            .unwrap_or(or)
    };
    let cost_b = match c.get("buyB") {
        Some(_) => Some(stack("buyB")?),
        None => None,
    };
    Some(Offer {
        cost: stack("buy")?,
        cost_b,
        result: stack("sell")?,
        uses: number("uses", 0),
        max_uses: number("maxUses", 4),
        reward_exp: number("rewardExp", 1) != 0,
        xp: number("xp", 1),
        special_price: number("specialPrice", 0),
        price_multiplier: match c.get("priceMultiplier") {
            Some(Nbt::Float(f)) => *f,
            _ => 0.0,
        },
        demand: number("demand", 0),
    })
}

fn saved(offer: &Offer) -> NbtCompound {
    let stack = |s: &ItemStack| Nbt::Compound(s.to_nbt());
    let mut c = NbtCompound::new()
        .with("buy", stack(&offer.cost))
        .with("sell", stack(&offer.result))
        .with("uses", Nbt::Int(offer.uses))
        .with("maxUses", Nbt::Int(offer.max_uses))
        .with("rewardExp", Nbt::Byte(offer.reward_exp.into()))
        .with("xp", Nbt::Int(offer.xp))
        .with("specialPrice", Nbt::Int(offer.special_price))
        .with("priceMultiplier", Nbt::Float(offer.price_multiplier))
        .with("demand", Nbt::Int(offer.demand));
    if let Some(cost) = &offer.cost_b {
        c.insert("buyB", stack(cost));
    }
    c
}

fn write(entity: &mut NbtCompound, merchant: &Merchant) {
    let mut data = entity
        .get(DATA)
        .and_then(Nbt::as_compound)
        .cloned()
        .unwrap_or_default();
    data.insert(
        "level",
        Nbt::Int(i32::try_from(merchant.level).unwrap_or(1)),
    );
    entity.insert(DATA, Nbt::Compound(data));
    entity.insert(XP, Nbt::Int(merchant.xp));
    if let Some(offers) = &merchant.offers {
        let recipes: Vec<Nbt> = offers.iter().map(|o| Nbt::Compound(saved(o))).collect();
        // Every entry is a compound, so the list is never mixed.
        if let Ok(recipes) = NbtList::new(recipes) {
            let offers = NbtCompound::new().with(RECIPES, Nbt::List(recipes));
            entity.insert(OFFERS, Nbt::Compound(offers));
        }
    }
}
