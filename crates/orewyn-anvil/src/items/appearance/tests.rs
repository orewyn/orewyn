use super::VanillaContainers;
use crate::model::{AppearanceFormat as _, Bucketed, MetadataValue, Text, VariantRegistry};
use crate::wire::{Nbt, NbtCompound, encode_to_vec};

fn shown(kind: &str, nbt: &NbtCompound) -> Vec<(u8, MetadataValue)> {
    VanillaContainers.appearance(kind, &encode_to_vec(nbt))
}

fn string(v: &str) -> Nbt {
    Nbt::String(v.to_owned())
}

#[test]
fn a_shorn_red_sheep_packs_its_colour_and_flag_in_one_byte() {
    let sheep = NbtCompound::new()
        .with("Color", Nbt::Byte(14))
        .with("Sheared", Nbt::Byte(1));
    assert_eq!(shown("sheep", &sheep), [(18, MetadataValue::Byte(0x1e))]);
}

#[test]
fn a_saved_pufferfish_stays_puffed_up() {
    let fish = NbtCompound::new().with("PuffState", Nbt::Int(2));
    assert_eq!(shown("pufferfish", &fish), [(17, MetadataValue::Int(2))]);
}

#[test]
fn a_named_tamed_wolf_shows_its_name_variant_and_collar() {
    let wolf = NbtCompound::new()
        .with("CustomName", string("Rex"))
        .with("CustomNameVisible", Nbt::Byte(1))
        .with("variant", string("minecraft:snowy"))
        .with("Owner", Nbt::IntArray(vec![1, 2, 3, 4]))
        .with("CollarColor", Nbt::Byte(11));
    let got = shown("wolf", &wolf);
    for want in [
        (2, MetadataValue::OptionalText(Text::plain("Rex"))),
        (3, MetadataValue::Bool(true)),
        (
            23,
            MetadataValue::Variant(VariantRegistry::Wolf, "snowy".into()),
        ),
        (18, MetadataValue::Byte(0x04)),
        (21, MetadataValue::Int(11)),
    ] {
        assert!(got.contains(&want), "{want:?} in {got:?}");
    }
}

#[test]
fn numbers_of_variants_are_read_and_unknown_ones_are_left_out() {
    let horse = NbtCompound::new().with("Variant", Nbt::Int(2 | 3 << 8));
    assert_eq!(
        shown("horse", &horse),
        [(19, MetadataValue::Int(2 | 3 << 8))]
    );
    let rabbit = NbtCompound::new().with("RabbitType", Nbt::Int(99));
    assert_eq!(shown("rabbit", &rabbit), [(18, MetadataValue::Int(99))]);
    let parrot = NbtCompound::new().with("Variant", Nbt::Int(7));
    assert_eq!(shown("parrot", &parrot), []);
    let cow = NbtCompound::new().with("variant", string("minecraft:purple"));
    assert_eq!(shown("cow", &cow), []);
    let slime = NbtCompound::new().with("Size", Nbt::Int(3));
    assert_eq!(shown("slime", &slime), [(18, MetadataValue::Int(4))]);
}

#[test]
fn a_chest_is_shown_only_on_a_mob_that_can_carry_one() {
    let chested = NbtCompound::new().with("ChestedHorse", Nbt::Byte(1));
    assert_eq!(shown("donkey", &chested), [(19, MetadataValue::Bool(true))]);
    assert_eq!(shown("skeleton_horse", &chested), []);
}

#[test]
fn a_bucket_gives_a_tadpole_and_an_axolotl_their_age_back() {
    for (kind, age) in [("tadpole", 12_000), ("axolotl", 6_000)] {
        let data = NbtCompound::new().with("Age", Nbt::Int(age));
        let components =
            NbtCompound::new().with("minecraft:bucket_entity_data", Nbt::Compound(data));
        let bytes = encode_to_vec(&components);
        let (nbt, read) = VanillaContainers.unbucketed(kind, &bytes);
        assert_eq!(read, age);
        let mob = Bucketed {
            nbt: &nbt,
            metadata: &[],
            age: read,
        };
        let kept = VanillaContainers.bucketed(kind, &mob);
        assert_eq!(kept, bytes, "{kind}");
    }
}

#[test]
fn a_stored_copper_golem_shows_its_weathering() {
    let golem = NbtCompound::new().with("weather_state", string("oxidized"));
    assert_eq!(
        shown("copper_golem", &golem),
        [(16, MetadataValue::WeatheringCopperState(3))]
    );
}

#[test]
fn a_saved_shulker_stays_on_its_wall_and_open() {
    let shulker = NbtCompound::new()
        .with("AttachFace", Nbt::Byte(2))
        .with("Peek", Nbt::Byte(30));
    let got = shown("shulker", &shulker);
    assert!(got.contains(&(16, MetadataValue::Direction(2))), "{got:?}");
    assert!(got.contains(&(17, MetadataValue::Byte(30))), "{got:?}");
}
