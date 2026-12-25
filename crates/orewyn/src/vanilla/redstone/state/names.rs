//! Which kind of block the engine takes each block name for.

use super::Kind;

/// The kind of a block, by its name.
pub(super) fn kind_of(name: &str) -> Kind {
    let Some(n) = name.strip_prefix("minecraft:") else {
        return Kind::Other;
    };
    let stone = matches!(
        n,
        "stone_button"
            | "polished_blackstone_button"
            | "stone_pressure_plate"
            | "polished_blackstone_pressure_plate"
    );
    let by_hand = !n.starts_with("iron_");
    match n {
        "redstone_wire" => Kind::Wire,
        "redstone_torch" => Kind::Torch,
        "redstone_wall_torch" => Kind::WallTorch,
        "redstone_block" => Kind::RedstoneBlock,
        "redstone_lamp" => Kind::Lamp,
        "repeater" => Kind::Repeater,
        "comparator" => Kind::Comparator,
        "lever" => Kind::Lever,
        "hopper" => Kind::Hopper,
        "dispenser" | "dropper" => Kind::Dispenser,
        "crafter" => Kind::Crafter,
        "redstone_ore" | "deepslate_redstone_ore" => Kind::RedstoneOre,
        "tnt" => Kind::Tnt,
        "piston" => Kind::Piston { sticky: false },
        "sticky_piston" => Kind::Piston { sticky: true },
        "piston_head" => Kind::PistonHead,
        "moving_piston" => Kind::MovingPiston,
        "slime_block" => Kind::Slime,
        "honey_block" => Kind::Honey,
        "tripwire" => Kind::Tripwire,
        "tripwire_hook" => Kind::TripwireHook,
        "target" => Kind::Target,
        "observer" => Kind::Observer,
        "note_block" => Kind::NoteBlock,
        "bell" => Kind::Bell,
        "trapped_chest" => Kind::TrappedChest,
        "jukebox" => Kind::Jukebox,
        "daylight_detector" => Kind::DaylightDetector,
        "big_dripleaf" => Kind::BigDripleaf,
        "air" | "cave_air" | "void_air" => Kind::Air,
        _ if n.ends_with("lightning_rod") => Kind::LightningRod,
        "lectern" => Kind::Lectern,
        "test_block" => Kind::TestBlock,
        "structure_block" => Kind::StructureBlock,
        _ if n.ends_with("copper_bulb") => Kind::CopperBulb,
        _ if n.ends_with("_shelf") => Kind::Shelf,
        "rail" => Kind::Rail,
        "powered_rail" | "activator_rail" => Kind::PoweredRail,
        "detector_rail" => Kind::DetectorRail,
        "light_weighted_pressure_plate" => Kind::WeightedPlate { max: 15 },
        "heavy_weighted_pressure_plate" => Kind::WeightedPlate { max: 150 },
        _ if n.ends_with("_button") => Kind::Button {
            ticks: if stone { 20 } else { 30 },
            wooden: !stone,
        },
        _ if n.ends_with("_pressure_plate") => Kind::Plate { wooden: !stone },
        _ if n.ends_with("_door") => Kind::Door { by_hand },
        _ if n.ends_with("_trapdoor") => Kind::Trapdoor { by_hand },
        _ if n.ends_with("_fence_gate") => Kind::Gate,
        _ => Kind::Other,
    }
}

/// The values of the `instrument` property of a note block, in the order of vanilla's
/// `NoteBlockInstrument`, whose ordinal a host answers for a block.
pub(crate) const INSTRUMENTS: [&str; 27] = [
    "harp",
    "basedrum",
    "snare",
    "hat",
    "bass",
    "flute",
    "bell",
    "guitar",
    "chime",
    "xylophone",
    "iron_xylophone",
    "cow_bell",
    "didgeridoo",
    "bit",
    "banjo",
    "pling",
    "trumpet",
    "trumpet_exposed",
    "trumpet_oxidized",
    "trumpet_weathered",
    "zombie",
    "skeleton",
    "creeper",
    "dragon",
    "wither_skeleton",
    "piglin",
    "custom_head",
];

/// The first instrument of a mob head. A head sounds from on top of a note block, and lets it
/// play although the block above is not air.
pub(crate) const HEADS: u8 = 20;
