//! Every component of the schema: vanilla's name, the packet variant and its stored form.
//! `save` matches every variant, so a component that the schema gains does not compile until
//! it has a row.

use crate::protocol::generated::types::DataComponent;
use crate::protocol::{Nbt, NbtCompound, VarInt};

use super::form::{Form, Std};
use super::kinds::contents::Typed;
use super::kinds::saved::Raw;
use super::limits;
use super::refs::{Entry, Holder, Set, Under};
use super::registries::Registries;

mod maps;

use maps::{BlockState, Compact, Contents, Levels, Listed, Named};

macro_rules! components {
    (
        stored { $($name:literal => $variant:ident: $form:expr,)+ }
        flags { $($flag_name:literal => $flag:ident,)+ }
        unsaved { $($unsaved:ident),+ }
    ) => {
        /// The packet form of a stored component; `None` for one that clients are not told
        /// about, or that is not as vanilla writes it.
        pub(super) fn load(name: &str, nbt: &Nbt, regs: &Registries) -> Option<DataComponent> {
            if !limits::allows(name, nbt, regs) {
                return None;
            }
            match name {
                $($name => Some(DataComponent::$variant {
                    value: Form::load(&$form, nbt, regs)?,
                }),)+
                $($flag_name => Some(DataComponent::$flag),)+
                // Sent, for the preview of a cartography table, and never saved.
                "minecraft:map_post_processing" => match nbt {
                    Nbt::Int(v) => Some(DataComponent::MapPostProcessing { value: VarInt(*v) }),
                    _ => None,
                },
                _ => None,
            }
        }

        /// Whether [`load`] reads a component of this name.
        pub(super) fn has_form(name: &str) -> bool {
            matches!(name, $($name)|+ | $($flag_name)|+)
        }

        /// The stored name and form of a component; `None` for one that vanilla does not save.
        pub(super) fn save(
            component: &DataComponent,
            regs: &Registries,
        ) -> Option<(&'static str, Nbt)> {
            let (name, value) = match component {
                $(DataComponent::$variant { value } => ($name, Form::save(&$form, value, regs)?),)+
                $(DataComponent::$flag => ($flag_name, Nbt::Compound(NbtCompound::new())),)+
                $(DataComponent::$unsaved { .. })|+ => return None,
            };
            limits::allows(name, &value, regs).then_some((name, value))
        }
    };
}

/// The names of the components that vanilla never saves, so no command may write them.
pub(super) const NEVER_SAVED: [&str; 3] = [
    "minecraft:creative_slot_lock",
    "minecraft:additional_trade_cost",
    "minecraft:map_post_processing",
];

// ponytail: the schema's union is `non_exhaustive`, so a new variant falls to the last arm
// of `save`. The test `every_variant_has_a_case` is what catches a missing row. Upgrade path:
// codegen leaves the attribute off unions that another crate must cover.
components! {
    stored {
        "minecraft:custom_data" => CustomData: Std,
        "minecraft:max_stack_size" => MaxStackSize: Std,
        "minecraft:max_damage" => MaxDamage: Std,
        "minecraft:damage" => Damage: Std,
        "minecraft:use_effects" => UseEffects: Std,
        "minecraft:custom_name" => CustomName: Std,
        "minecraft:minimum_attack_charge" => MinimumAttackCharge: Std,
        "minecraft:damage_type" => DamageType: Entry("damage_type"),
        "minecraft:item_name" => ItemName: Std,
        "minecraft:item_model" => ItemModel: Std,
        "minecraft:lore" => Lore: Std,
        "minecraft:rarity" => Rarity: Std,
        "minecraft:enchantments" => Enchantments: Levels,
        "minecraft:can_place_on" => CanPlaceOn: Compact,
        "minecraft:can_break" => CanBreak: Compact,
        "minecraft:attribute_modifiers" => AttributeModifiers: Std,
        "minecraft:custom_model_data" => CustomModelData: Std,
        "minecraft:tooltip_display" => TooltipDisplay: Std,
        "minecraft:repair_cost" => RepairCost: Std,
        "minecraft:enchantment_glint_override" => EnchantmentGlintOverride: Std,
        "minecraft:intangible_projectile" => IntangibleProjectile: Raw,
        "minecraft:food" => Food: Std,
        "minecraft:consumable" => Consumable: Std,
        "minecraft:use_remainder" => UseRemainder: Std,
        "minecraft:use_cooldown" => UseCooldown: Std,
        "minecraft:damage_resistant" => DamageResistant: Under("types", Set("damage_type")),
        "minecraft:tool" => Tool: Std,
        "minecraft:weapon" => Weapon: Std,
        "minecraft:attack_range" => AttackRange: Std,
        "minecraft:enchantable" => Enchantable: Under("value", Std),
        "minecraft:equippable" => Equippable: Std,
        "minecraft:repairable" => Repairable: Under("items", Set("item")),
        "minecraft:tooltip_style" => TooltipStyle: Std,
        "minecraft:death_protection" => DeathProtection: Listed("death_effects"),
        "minecraft:blocks_attacks" => BlocksAttacks: Std,
        "minecraft:piercing_weapon" => PiercingWeapon: Std,
        "minecraft:kinetic_weapon" => KineticWeapon: Std,
        "minecraft:attack_animation" => AttackAnimation: Std,
        "minecraft:interact_animation" => InteractAnimation: Std,
        "minecraft:block_transformer" => BlockTransformer: Entry("block_transformer"),
        "minecraft:villager_food" => VillagerFood: Under("nutrition", Std),
        "minecraft:dispense_behavior" => DispenseBehavior: Raw,
        "minecraft:stored_enchantments" => StoredEnchantments: Levels,
        "minecraft:dye" => Dye: Std,
        "minecraft:dyed_color" => DyedColor: Std,
        "minecraft:map_id" => MapId: Std,
        "minecraft:map_decorations" => MapDecorations: Raw,
        "minecraft:charged_projectiles" => ChargedProjectiles: Std,
        "minecraft:bundle_contents" => BundleContents: Std,
        "minecraft:potion_contents" => PotionContents: Std,
        "minecraft:potion_duration_scale" => PotionDurationScale: Std,
        "minecraft:suspicious_stew_effects" => SuspiciousStewEffects: Std,
        "minecraft:writable_book_content" => WritableBookContent: Listed("pages"),
        "minecraft:written_book_content" => WrittenBookContent: Std,
        "minecraft:trim" => Trim: Std,
        "minecraft:debug_stick_state" => DebugStickState: Raw,
        "minecraft:entity_data" => EntityData: Typed("entity_type"),
        "minecraft:bucket_entity_data" => BucketEntityData: Std,
        "minecraft:block_entity_data" => BlockEntityData: Typed("block_entity_type"),
        "minecraft:instrument" => Instrument: Holder("instrument"),
        "minecraft:provides_trim_material" => ProvidesTrimMaterial: Holder("trim_material"),
        "minecraft:ominous_bottle_amplifier" => OminousBottleAmplifier: Std,
        "minecraft:recipes" => Recipes: Raw,
        "minecraft:jukebox_playable" => JukeboxPlayable: Holder("jukebox_song"),
        "minecraft:provides_banner_patterns" => ProvidesBannerPatterns: Set("banner_pattern"),
        "minecraft:lodestone_tracker" => LodestoneTracker: Std,
        "minecraft:firework_explosion" => FireworkExplosion: Std,
        "minecraft:fireworks" => Fireworks: Std,
        "minecraft:profile" => Profile: Std,
        "minecraft:note_block_sound" => NoteBlockSound: Std,
        "minecraft:banner_patterns" => BannerPatterns: Std,
        "minecraft:base_color" => BaseColor: Std,
        "minecraft:pot_decorations" => PotDecorations: Std,
        "minecraft:container" => Container: Contents,
        "minecraft:block_state" => BlockState: BlockState,
        "minecraft:bees" => Bees: Std,
        "minecraft:sulfur_cube_content" => SulfurCubeContent: Std,
        "minecraft:lock" => Lock: Raw,
        "minecraft:container_loot" => ContainerLoot: Raw,
        "minecraft:break_sound" => BreakSound: Holder("sound_event"),
        "minecraft:compostable" => Compostable: Under("layers", Std),
        "minecraft:cooking_fuel" => CookingFuel: Std,
        "minecraft:brewing_fuel" => BrewingFuel: Std,
        "minecraft:mob_visibility" => MobVisibility: Std,
        "minecraft:villager/variant" => VillagerVariant: Entry("villager_type"),
        "minecraft:wolf/variant" => WolfVariant: Entry("wolf_variant"),
        "minecraft:wolf/sound_variant" => WolfSoundVariant: Entry("wolf_sound_variant"),
        "minecraft:wolf/collar" => WolfCollar: Std,
        "minecraft:fox/variant" => FoxVariant: Named(&[("red", 0), ("snow", 1)]),
        "minecraft:salmon/size" => SalmonSize:
            Named(&[("small", 0), ("medium", 1), ("large", 2)]),
        "minecraft:parrot/variant" => ParrotVariant: Named(maps::PARROTS),
        "minecraft:tropical_fish/pattern" => TropicalFishPattern: Named(maps::FISH),
        "minecraft:tropical_fish/base_color" => TropicalFishBaseColor: Std,
        "minecraft:tropical_fish/pattern_color" => TropicalFishPatternColor: Std,
        "minecraft:mooshroom/variant" => MooshroomVariant: Named(&[("red", 0), ("brown", 1)]),
        "minecraft:rabbit/variant" => RabbitVariant: Named(maps::RABBITS),
        "minecraft:pig/variant" => PigVariant: Entry("pig_variant"),
        "minecraft:pig/sound_variant" => PigSoundVariant: Entry("pig_sound_variant"),
        "minecraft:cow/variant" => CowVariant: Entry("cow_variant"),
        "minecraft:cow/sound_variant" => CowSoundVariant: Entry("cow_sound_variant"),
        "minecraft:chicken/variant" => ChickenVariant: Entry("chicken_variant"),
        "minecraft:chicken/sound_variant" => ChickenSoundVariant: Entry("chicken_sound_variant"),
        "minecraft:zombie_nautilus/variant" => ZombieNautilusVariant:
            Entry("zombie_nautilus_variant"),
        "minecraft:frog/variant" => FrogVariant: Entry("frog_variant"),
        "minecraft:horse/variant" => HorseVariant: Named(maps::HORSES),
        "minecraft:painting/variant" => PaintingVariant: Holder("painting_variant"),
        "minecraft:llama/variant" => LlamaVariant: Named(maps::LLAMAS),
        "minecraft:axolotl/variant" => AxolotlVariant: Named(maps::AXOLOTLS),
        "minecraft:cat/variant" => CatVariant: Entry("cat_variant"),
        "minecraft:cat/sound_variant" => CatSoundVariant: Entry("cat_sound_variant"),
        "minecraft:cat/collar" => CatCollar: Std,
        "minecraft:sheep/color" => SheepColor: Std,
        "minecraft:shulker/color" => ShulkerColor: Std,
        "minecraft:provides_pottery_pattern" => ProvidesPotteryPattern:
            Entry("decorated_pot_pattern"),
        "minecraft:sign_text_front" => SignTextFront: Std,
        "minecraft:sign_text_back" => SignTextBack: Std,
        "minecraft:cushion/color" => CushionColor: Std,
    }
    flags {
        "minecraft:unbreakable" => Unbreakable,
        "minecraft:glider" => Glider,
        "minecraft:waxed" => Waxed,
    }
    unsaved { CreativeSlotLock, AdditionalTradeCost, MapPostProcessing }
}
