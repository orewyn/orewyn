//! One module for each family of blocks, and the table that picks one by Java class.

mod attached;
mod axis;
mod bed;
mod chest;
mod connect;
mod door;
mod double;
mod facing;
pub(crate) mod fire;
mod gate;
mod grass;
mod multiface;
mod plain;
mod plant;
mod slab;
mod stack;
mod stairs;
mod torch;
mod wall;

pub(crate) use plain::Plain;

use crate::blocks::family::Family;

/// Java classes and their families. The first class that a block is of wins, so a more specific
/// class stands before its base. A block of none of them is plain.
pub(crate) const TABLE: &[(&str, &dyn Family)] = &[
    ("FireBlock", &fire::Fire),
    ("SoulFireBlock", &fire::SoulFire),
    ("SlabBlock", &slab::Slab),
    ("StairBlock", &stairs::Stairs),
    ("DoorBlock", &door::Door),
    ("AbstractBedBlock", &bed::Bed),
    ("SmallDripleafBlock", &double::Double),
    ("DoublePlantBlock", &double::Double),
    ("WallBlock", &wall::Wall),
    ("FenceBlock", &connect::Fence),
    ("IronBarsBlock", &connect::Pane),
    ("FenceGateBlock", &gate::FenceGate),
    ("TrapDoorBlock", &gate::TrapDoor),
    ("BaseTorchBlock", &torch::Torch),
    ("StandingSignBlock", &torch::Sign),
    ("WallSignBlock", &torch::Sign),
    ("AbstractBannerBlock", &torch::Sign),
    ("AbstractSkullBlock", &torch::Skull),
    ("BaseCoralFanBlock", &torch::CoralFan),
    ("CeilingHangingSignBlock", &torch::HangingSign),
    ("WallHangingSignBlock", &torch::HangingSign),
    ("LadderBlock", &attached::Ladder),
    ("FaceAttachedHorizontalDirectionalBlock", &attached::OnFace),
    ("LanternBlock", &attached::Lantern),
    ("BasePressurePlateBlock", &attached::OnTop),
    ("BaseRailBlock", &attached::Rail),
    ("RedStoneWireBlock", &attached::OnTop),
    ("DiodeBlock", &attached::Diode),
    ("CocoaBlock", &attached::Cocoa),
    ("SnowLayerBlock", &stack::Snow),
    ("AbstractCandleBlock", &stack::Candle),
    ("SeaPickleBlock", &stack::Pickle),
    ("TurtleEggBlock", &stack::Egg),
    ("MultifaceBlock", &multiface::Multiface),
    ("VineBlock", &multiface::Vine),
    ("SnowyBlock", &grass::Snowy),
    ("CropBlock", &plant::OnFarmland),
    ("StemBlock", &plant::OnFarmland),
    ("NetherWartBlock", &plant::OnSoulSand),
    ("GrowingPlantBlock", &plant::Growing),
    ("SporeBlossomBlock", &plant::Hanging),
    ("HangingRootsBlock", &plant::Hanging),
    ("LeavesBlock", &plant::Leaves),
    ("RotatedPillarBlock", &axis::Pillar),
    ("ChestBlock", &chest::Chest),
    ("EnderChestBlock", &chest::FacingPlayer),
    ("AbstractFurnaceBlock", &chest::FacingPlayer),
    ("BarrelBlock", &chest::TowardPlayer),
    ("DispenserBlock", &chest::TowardPlayer),
    ("HopperBlock", &facing::Hopper),
    ("ObserverBlock", &facing::Observer),
    ("AnvilBlock", &facing::Anvil),
    ("RodBlock", &facing::Clicked),
    ("AbstractCrystalClusterBlock", &facing::Clicked),
    ("ShulkerBoxBlock", &facing::Clicked),
    ("CampfireBlock", &facing::Campfire),
];
