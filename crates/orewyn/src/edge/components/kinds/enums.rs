//! The enums of the schema, which vanilla stores by name.

use crate::protocol::generated::types::{
    AttributeOperation, DyeColor, EquipmentSlot, EquipmentSlotGroup, FireworkShape,
    ItemUseAnimation, Rarity, SwingAnimationType,
};

use crate::edge::components::form::names;

names!(Rarity { Common = "common", Uncommon = "uncommon", Rare = "rare", Epic = "epic" });
names!(DyeColor {
    White = "white", Orange = "orange", Magenta = "magenta", LightBlue = "light_blue",
    Yellow = "yellow", Lime = "lime", Pink = "pink", Gray = "gray", LightGray = "light_gray",
    Cyan = "cyan", Purple = "purple", Blue = "blue", Brown = "brown", Green = "green",
    Red = "red", Black = "black",
});
names!(ItemUseAnimation {
    None = "none", Eat = "eat", Drink = "drink", Block = "block", Bow = "bow",
    Trident = "trident", Crossbow = "crossbow", Spyglass = "spyglass", TootHorn = "toot_horn",
    Brush = "brush", Bundle = "bundle", Spear = "spear",
});
names!(SwingAnimationType { None = "none", Whack = "whack", Stab = "stab" });
names!(EquipmentSlot {
    Mainhand = "mainhand", Feet = "feet", Legs = "legs", Chest = "chest", Head = "head",
    Offhand = "offhand", Body = "body", Saddle = "saddle",
});
names!(EquipmentSlotGroup {
    Any = "any", Mainhand = "mainhand", Offhand = "offhand", Hand = "hand", Feet = "feet",
    Legs = "legs", Chest = "chest", Head = "head", Armor = "armor", Body = "body",
    Saddle = "saddle",
});
names!(AttributeOperation {
    AddValue = "add_value",
    AddMultipliedBase = "add_multiplied_base",
    AddMultipliedTotal = "add_multiplied_total",
});
names!(FireworkShape {
    SmallBall = "small_ball", LargeBall = "large_ball", Star = "star", Creeper = "creeper",
    Burst = "burst",
});
