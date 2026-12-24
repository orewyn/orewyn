//! The triggers: one table, one small file for each.
//!
//! A file says which condition fields a trigger has, what each field is checked
//! against, and which fact identifies the few criteria an event can satisfy.
//! A new trigger is a file in `types/` and a line in the table below.

mod spec;
mod types;

pub use spec::{Field, Kind, Spec};

use crate::vanilla::progress::Fact;

macro_rules! triggers {
    ($($variant:ident => $name:ident,)+) => {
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
                    $(Self::$variant => &types::$name::SPEC,)+
                }
            }
        }
    };
}

triggers! {
    AllayDropItemOnBlock => allay_drop_item_on_block,
    AnyBlockUse => any_block_use,
    AvoidVibration => avoid_vibration,
    BeeNestDestroyed => bee_nest_destroyed,
    BredAnimals => bred_animals,
    BrewedPotion => brewed_potion,
    ChangedDimension => changed_dimension,
    ChanneledLightning => channeled_lightning,
    ConstructBeacon => construct_beacon,
    ConsumeItem => consume_item,
    CrafterRecipeCrafted => crafter_recipe_crafted,
    CuredZombieVillager => cured_zombie_villager,
    DefaultBlockUse => default_block_use,
    EffectsChanged => effects_changed,
    EnchantedItem => enchanted_item,
    EnterBlock => enter_block,
    EntityHurtPlayer => entity_hurt_player,
    EntityKilledPlayer => entity_killed_player,
    FallAfterExplosion => fall_after_explosion,
    FallFromHeight => fall_from_height,
    FilledBucket => filled_bucket,
    FishingRodHooked => fishing_rod_hooked,
    HeroOfTheVillage => hero_of_the_village,
    Impossible => impossible,
    InventoryChanged => inventory_changed,
    ItemDurabilityChanged => item_durability_changed,
    ItemUsedOnBlock => item_used_on_block,
    KillMobNearSculkCatalyst => kill_mob_near_sculk_catalyst,
    KilledByArrow => killed_by_arrow,
    Levitation => levitation,
    LightningStrike => lightning_strike,
    Location => location,
    NetherTravel => nether_travel,
    PlacedBlock => placed_block,
    PlayerGeneratesContainerLoot => player_generates_container_loot,
    PlayerHurtEntity => player_hurt_entity,
    PlayerInteractedWithEntity => player_interacted_with_entity,
    PlayerKilledEntity => player_killed_entity,
    PlayerShearedEquipment => player_sheared_equipment,
    RecipeCrafted => recipe_crafted,
    RecipeUnlocked => recipe_unlocked,
    RideEntityInLava => ride_entity_in_lava,
    ShotCrossbow => shot_crossbow,
    SleptInBed => slept_in_bed,
    SlideDownBlock => slide_down_block,
    SpearMobs => spear_mobs,
    StartedRiding => started_riding,
    SummonedEntity => summoned_entity,
    TameAnimal => tame_animal,
    TargetHit => target_hit,
    ThrownItemPickedUpByEntity => thrown_item_picked_up_by_entity,
    ThrownItemPickedUpByPlayer => thrown_item_picked_up_by_player,
    Tick => tick,
    UsedEnderEye => used_ender_eye,
    UsedTotem => used_totem,
    UsingItem => using_item,
    VillagerTrade => villager_trade,
    VoluntaryExile => voluntary_exile,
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
/// `facts` is a record keyed by the trigger's fact names; see each file in
/// `trigger/types/`. `player` describes the acting player as an entity.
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
