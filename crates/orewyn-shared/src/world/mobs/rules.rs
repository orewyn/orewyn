//! What a mob does when it breeds, is tamed, healed or armoured, is sheared or brushed, eats grass or lays. The core keeps
//! the body. In a world whose mobs are a plugin's, these are the rules of that plugin
//! ([ADR-0730](../../../../../docs/adr/ADR-0730-the-provider-of-mobs-gives-the-rules-of-their-bodies.md)).

use alloc::string::String;
use alloc::vec::Vec;

use super::{GearSlot, MAX_TYPE_ITEMS, SpawnGear};

/// The longest name of a loot table, sound, item or type in a rule.
const LONGEST: usize = 256;
/// The most experience that one breeding gives.
const MOST_EXPERIENCE: u32 = 1_000;

/// The rules of one type of mob. A rule that is absent means that the type does not do it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MobRules {
    /// A grown one that eats its food falls in love, and two in love can have a baby.
    pub breeding: Option<Breeding>,
    /// An item tames it, or wins its trust. A wild one takes such an item as a try to tame
    /// it, not as food to breed by.
    pub taming: Option<Taming>,
    /// The babies of its tamed ones are born without an owner. A type without it gives them
    /// the owner of a parent.
    pub wild_young: bool,
    /// Food that heals a tamed one that is hurt. One that eats it is healed before it falls
    /// in love.
    pub healing: Vec<Healing>,
    /// Only a tamed one takes food. A wild one neither falls in love nor grows by any.
    pub tamed_food: bool,
    /// Shears take something from it.
    pub shearing: Option<Shearing>,
    /// A brush takes something from it.
    pub brushing: Option<Brushing>,
    /// What a bite of grass does.
    pub grazing: Option<Grazing>,
    /// What it drops when its mind says that it lays.
    pub laying: Option<Laying>,
    /// The armour that the owner of a grown tamed one puts on it. It takes the hits for it.
    pub armor: Option<BodyArmor>,
    /// What a new one holds and wears, such as a skeleton's bow. It drops and is saved as
    /// the gear of every mob.
    pub gear: Vec<SpawnGear>,
}

/// How two mobs of a type have a baby, or drop an item as a sniffer drops its egg.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Breeding {
    /// The ticks for which a fed one is in love.
    pub love: u16,
    /// The ticks before a parent can be in love again.
    pub rest: u32,
    /// The ticks that the baby takes to grow up.
    pub growth: u32,
    /// The least and the most experience that a breeding gives.
    pub experience: [u32; 2],
    /// The item, as `namespace:name`, that a breeding drops instead of a baby. `None`
    /// makes a baby. With an item, `growth` is not used.
    pub item: Option<String>,
}

/// How a player tames a mob of a type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Taming {
    /// The items, each as `namespace:name`. Any of them does.
    pub items: Vec<String>,
    /// One use in this many tames. 1 always does.
    pub one_in: u32,
    /// The mob only comes to trust players, as an ocelot: it gets no owner and takes no
    /// order to sit. Its mind is told that it is tamed.
    pub trusts: bool,
}

/// An item that heals a tamed mob, and by how much.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Healing {
    /// The item, as `namespace:name`. It does not have to be one that the type eats.
    pub item: String,
    /// The health that one of it gives back, in half hearts. At least 1.
    pub health: u16,
}

/// The armour of a tamed mob, in its body slot. While it wears one of `items`, a hit takes
/// its durability and not the health of the mob, unless the damage type is in
/// `#bypasses_wolf_armor`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BodyArmor {
    /// The items that are its armour, each as `namespace:name`.
    pub items: Vec<String>,
    /// What its owner repairs a worn one with.
    pub repairs: Vec<Repair>,
    /// Its owner takes one off with shears, with this sound, as `item.armor.unequip_wolf`.
    /// The armour drops as it is, and the shears wear. Empty for no sound. `None`: shears
    /// do not take it off.
    pub shears_off: Option<String>,
}

/// An item that repairs the armour of a tamed mob, and by how much.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repair {
    /// The item, as `namespace:name`.
    pub item: String,
    /// The durability that one of it gives back. At least 1.
    pub durability: u16,
    /// The sound of it, as `item.wolf_armor.repair`. Empty for none.
    pub sound: String,
}

impl BodyArmor {
    fn is_valid(&self) -> bool {
        let fits = |name: &str| !name.is_empty() && name.len() <= LONGEST;
        (1..=MAX_TYPE_ITEMS).contains(&self.items.len())
            && self.items.iter().all(|i| fits(i))
            && self.repairs.len() <= MAX_TYPE_ITEMS
            && self
                .repairs
                .iter()
                .all(|r| fits(&r.item) && r.durability > 0 && r.sound.len() <= LONGEST)
            && self.shears_off.as_ref().is_none_or(|s| s.len() <= LONGEST)
    }
}

/// What shears take from a grown mob of a type. A sheep, a snow golem and a bogged show that
/// they are shorn and give no more until they are not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shearing {
    /// The loot table that is rolled for the mob. Not used with `worn`.
    pub table: String,
    /// The type, without `minecraft:`, that the mob turns into, as a mooshroom does.
    pub becomes: Option<String>,
    /// The shears take what the mob wears instead, as the poppy of a copper golem.
    pub worn: Option<Worn>,
}

/// A piece of the gear of a mob that shears take off it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worn {
    /// Where the mob wears it.
    pub slot: GearSlot,
    /// Only this item, as `namespace:name`, comes off. `None` takes whatever is there.
    pub item: Option<String>,
}

/// What a brush takes from a grown mob of a type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Brushing {
    /// The item, as `namespace:name`, that drops.
    pub item: String,
    /// The sound of it, as `entity.armadillo.brush`. Empty for none.
    pub sound: String,
    /// The durability that it costs the brush.
    pub wear: u32,
}

/// What a mob of a type gets from the grass that its mind bites.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent facts, not a state"
)]
pub struct Grazing {
    /// It eats the plant that it stands in, if sheep can eat it.
    pub plants: bool,
    /// It turns the grass block below it to dirt.
    pub turf: bool,
    /// The seconds that a bite takes off the growing of a baby.
    pub growth: u32,
    /// A shorn one is no longer shorn.
    pub regrows: bool,
}

/// What a grown mob of a type drops when its mind says that it lays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Laying {
    /// The loot table that is rolled for the mob.
    pub table: String,
    /// The sound that it makes, as `entity.chicken.egg`. Empty for none.
    pub sound: String,
}

impl MobRules {
    /// Whether every number and name is one that the core takes.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        let fits = |name: &str| !name.is_empty() && name.len() <= LONGEST;
        let ticks = |n: u32| i32::try_from(n).is_ok();
        self.breeding.as_ref().is_none_or(|b| {
            let [least, most] = b.experience;
            ticks(b.rest)
                && ticks(b.growth)
                && least <= most
                && most <= MOST_EXPERIENCE
                && b.item.as_deref().is_none_or(fits)
        }) && self.taming.as_ref().is_none_or(|t| {
            (1..=MAX_TYPE_ITEMS).contains(&t.items.len())
                && t.items.iter().all(|i| fits(i))
                && t.one_in > 0
        }) && self.healing.len() <= MAX_TYPE_ITEMS
            && self.healing.iter().all(|h| fits(&h.item) && h.health > 0)
            && self.shearing.as_ref().is_none_or(|s| {
                s.worn
                    .as_ref()
                    .map_or_else(|| fits(&s.table), |w| w.item.as_deref().is_none_or(fits))
                    && s.becomes.as_deref().is_none_or(fits)
            })
            && self
                .brushing
                .as_ref()
                .is_none_or(|b| fits(&b.item) && b.sound.len() <= LONGEST)
            && self
                .laying
                .as_ref()
                .is_none_or(|l| fits(&l.table) && l.sound.len() <= LONGEST)
            && self.armor.as_ref().is_none_or(BodyArmor::is_valid)
            && self.gear.len() <= MAX_TYPE_ITEMS
            && self.gear.iter().all(|g| fits(&g.item) && g.one_in > 0)
    }
}
