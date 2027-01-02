//! The triggers: one table.
//!
//! A line of it says which condition fields a trigger has, what each field is
//! checked against, and which fact identifies the few criteria an event can
//! satisfy. A new trigger is a line in the table.

mod spec;

pub use spec::{Field, Kind, Spec};

use crate::vanilla::progress::{Fact, TagKind};

// The fact path of a condition field: its own name, unless the table states another.
macro_rules! path {
    ($field:ident) => {
        &[stringify!($field)]
    };
    ($field:ident [$($part:literal),*]) => {
        &[$($part),*]
    };
}

macro_rules! triggers {
    ($($variant:ident => $name:ident($(
        $field:ident $([$($part:literal),*])?: $kind:ident $(($tag:ident))?
    ),* $(,)?) by [$($subject:literal),*],)+) => {
        /// A kind of thing that happens to a player, as vanilla names it.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        pub enum Trigger {
            $(
                #[doc = concat!("`minecraft:", stringify!($name), "`")]
                $variant,
            )+
        }

        impl Trigger {
            /// Every trigger, in table order.
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            /// The path of the trigger's identifier.
            #[must_use]
            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => stringify!($name),)+
                }
            }

            /// The trigger's conditions and index subject.
            #[must_use]
            pub fn spec(self) -> &'static Spec {
                match self {
                    $(Self::$variant => const {
                        &Spec {
                            fields: &[$(Field::new(
                                stringify!($field),
                                path!($field $([$($part),*])?),
                                Kind::$kind $((TagKind::$tag))?,
                            )),*],
                            subject: &[$($subject),*],
                        }
                    },)+
                }
            }
        }
    };
}

// Each trigger's path, its condition fields with what each is checked against, and
// the fact that picks the criteria worth checking. A field is checked against the
// fact of its own name unless brackets state another path. An event's facts are the
// first names of those paths and `player`; `inventory_changed` also carries `items`,
// the whole inventory, and `changed`, the stack that changed.
triggers! {
    AllayDropItemOnBlock => allay_drop_item_on_block(
        location: Condition,
    ) by ["location", "block", "id"],
    AnyBlockUse => any_block_use(location: Condition) by ["location", "block", "id"],
    AvoidVibration => avoid_vibration() by [],
    BeeNestDestroyed => bee_nest_destroyed(
        blocks["block", "id"]: Ids(Block), state["block", "state"]: State, item: Item,
        num_bees_inside: Range,
    ) by ["block", "id"],
    BredAnimals => bred_animals(parent: Condition, partner: Condition, child: Condition) by [],
    BrewedPotion => brewed_potion(potion: Ids(None)) by ["potion"],
    ChangedDimension => changed_dimension(from: Ids(None), to: Ids(None)) by ["to"],
    ChanneledLightning => channeled_lightning(victims: Conditions) by [],
    ConstructBeacon => construct_beacon(level: Range) by [],
    ConsumeItem => consume_item(item: Item) by ["item", "id"],
    CrafterRecipeCrafted => crafter_recipe_crafted(
        recipes["recipe"]: Ids(None), ingredients: DistinctItems,
    ) by ["recipe"],
    CuredZombieVillager => cured_zombie_villager(zombie: Condition, villager: Condition) by [],
    DefaultBlockUse => default_block_use(location: Condition) by ["location", "block", "id"],
    EffectsChanged => effects_changed(effects: Effects, source: Condition) by [],
    EnchantedItem => enchanted_item(item: Item, levels: Range) by ["item", "id"],
    EnterBlock => enter_block(
        blocks["block", "id"]: Ids(Block), state["block", "state"]: State,
    ) by ["block", "id"],
    EntityHurtPlayer => entity_hurt_player(damage: Damage) by [],
    EntityKilledPlayer => entity_killed_player(
        entity: Condition, killing_blow: DamageSource,
    ) by ["entity", "type"],
    FallAfterExplosion => fall_after_explosion(
        start_position: Location, distance: Distance, cause: Condition,
    ) by [],
    FallFromHeight => fall_from_height(start_position: Location, distance: Distance) by [],
    FilledBucket => filled_bucket(item: Item) by ["item", "id"],
    FishingRodHooked => fishing_rod_hooked(
        rod: Item, entity: Condition, item: Item,
    ) by ["item", "id"],
    HeroOfTheVillage => hero_of_the_village() by [],
    Impossible => impossible() by [],
    InventoryChanged => inventory_changed(items[]: Inventory, slots: Slots) by ["changed", "id"],
    ItemDurabilityChanged => item_durability_changed(
        item: Item, durability: Range, delta: Range,
    ) by ["item", "id"],
    ItemUsedOnBlock => item_used_on_block(location: Condition) by ["location", "block", "id"],
    KillMobNearSculkCatalyst => kill_mob_near_sculk_catalyst(
        entity: Condition, killing_blow: DamageSource,
    ) by ["entity", "type"],
    KilledByArrow => killed_by_arrow(
        victims: DistinctConditions, unique_entity_types: Range, fired_from_weapon: Item,
    ) by [],
    Levitation => levitation(distance: Distance, duration: Range) by [],
    LightningStrike => lightning_strike(lightning: Condition, bystander: Condition) by [],
    Location => location() by ["player", "location", "biome"],
    NetherTravel => nether_travel(start_position: Location, distance: Distance) by [],
    PlacedBlock => placed_block(location: Condition) by ["location", "block", "id"],
    PlayerGeneratesContainerLoot => player_generates_container_loot(
        loot_tables["loot_table"]: Ids(None),
    ) by ["loot_table"],
    PlayerHurtEntity => player_hurt_entity(damage: Damage, entity: Condition) by ["entity", "type"],
    PlayerInteractedWithEntity => player_interacted_with_entity(
        item: Item, entity: Condition,
    ) by ["entity", "type"],
    PlayerKilledEntity => player_killed_entity(
        entity: Condition, killing_blow: DamageSource,
    ) by ["entity", "type"],
    PlayerShearedEquipment => player_sheared_equipment(
        item: Item, entity: Condition,
    ) by ["entity", "type"],
    RecipeCrafted => recipe_crafted(
        recipes["recipe"]: Ids(None), ingredients: DistinctItems,
    ) by ["recipe"],
    RecipeUnlocked => recipe_unlocked(recipes["recipe"]: Ids(None)) by ["recipe"],
    RideEntityInLava => ride_entity_in_lava(start_position: Location, distance: Distance) by [],
    ShotCrossbow => shot_crossbow(item: Item) by ["item", "id"],
    SleptInBed => slept_in_bed() by [],
    SlideDownBlock => slide_down_block(
        blocks["block", "id"]: Ids(Block), state["block", "state"]: State,
    ) by ["block", "id"],
    SpearMobs => spear_mobs(count: Least) by [],
    StartedRiding => started_riding() by [],
    SummonedEntity => summoned_entity(entity: Condition) by ["entity", "type"],
    TameAnimal => tame_animal(entity: Condition) by ["entity", "type"],
    TargetHit => target_hit(signal_strength: Range, projectile: Condition) by [],
    ThrownItemPickedUpByEntity => thrown_item_picked_up_by_entity(
        item: Item, entity: Condition,
    ) by ["entity", "type"],
    ThrownItemPickedUpByPlayer => thrown_item_picked_up_by_player(
        item: Item, entity: Condition,
    ) by ["entity", "type"],
    Tick => tick() by [],
    UsedEnderEye => used_ender_eye(distance: Range) by [],
    UsedTotem => used_totem(item: Item) by ["item", "id"],
    UsingItem => using_item(item: Item) by ["item", "id"],
    VillagerTrade => villager_trade(villager: Condition, item: Item) by ["item", "id"],
    VoluntaryExile => voluntary_exile() by [],
}

impl Trigger {
    /// The trigger named by an identifier such as `minecraft:tick`.
    #[must_use]
    pub fn by_id(id: &str) -> Option<Self> {
        let name = id.strip_prefix("minecraft:").unwrap_or(id);
        Self::ALL.iter().copied().find(|t| t.name() == name)
    }
}

/// Something that happened to a player, for the kernel to feed.
///
/// `facts` is a record keyed by the trigger's fact names; see the table in this
/// module. `player` describes the acting player as an entity.
#[derive(Debug, Clone, PartialEq)]
pub struct TriggerEvent {
    /// What kind of thing happened.
    pub trigger: Trigger,
    /// What is known about it.
    pub facts: Fact,
}

impl TriggerEvent {
    /// An event with no facts yet; add them with [`TriggerEvent::with`].
    #[must_use]
    pub fn new(trigger: Trigger) -> Self {
        Self {
            trigger,
            facts: Fact::record::<&'static str>([]),
        }
    }

    /// This event with one more fact.
    #[must_use]
    pub fn with(mut self, key: &'static str, fact: Fact) -> Self {
        self.facts = self.facts.with(key, fact);
        self
    }
}
