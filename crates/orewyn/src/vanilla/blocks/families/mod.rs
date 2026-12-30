//! One module for each family of blocks, and the table that picks one by Java class.

mod attached;
mod axis;
mod bed;
pub(crate) mod beehive;
mod bell;
pub(crate) mod cake;
pub(crate) mod campfire;
pub(crate) mod cauldron;
pub(super) use cauldron::filled;
pub(crate) mod chest;
pub(crate) mod composter;
mod connect;
pub(crate) mod creaking;
mod door;
mod double;
pub(crate) mod egg;
pub(crate) mod eyeblossom;
mod facing;
pub(crate) mod falling;
pub(crate) mod fire;
pub(crate) mod fluid;
mod gate;
pub(crate) mod ghast;
mod golem;
mod grass;
pub(crate) mod growth;
pub(crate) mod hand;
mod hanging;
mod multiface;
mod plain;
mod plant;
pub(crate) mod plants;
pub(crate) mod portal;
pub(crate) mod pots;
mod pumpkin;
mod scaffolding;
pub(crate) mod shot;
mod slab;
pub(crate) mod speleothem;
mod stack;
mod stairs;
pub(crate) mod statue;
pub(crate) mod sulfur;
mod torch;
mod wall;

pub(crate) use plain::Plain;

use crate::vanilla::blocks::by_state::ByState;
use crate::vanilla::blocks::family::Family;
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::{State, StateRegistry, flag};

/// Java classes and their families. The first class that a block is of wins, so a more specific
/// class stands before its base. A block of none of them is plain.
pub(crate) const TABLE: &[(&str, &dyn Family)] = &[
    ("FireBlock", &fire::Fire),
    ("SoulFireBlock", &fire::SoulFire),
    ("LiquidBlock", &fluid::Bubble),
    ("BubbleColumnBlock", &fluid::Bubble),
    ("BellBlock", &bell::Bell),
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
    ("FlowerPotBlock", &pots::FlowerPot),
    ("EyeblossomBlock", &eyeblossom::Eyeblossom),
    ("DecoratedPotBlock", &pots::DecoratedPot),
    ("BaseCoralPlantTypeBlock", &plants::Coral),
    ("CoralBlock", &plants::Coral),
    ("BambooStalkBlock", &plants::BambooStalk),
    ("BambooSaplingBlock", &plants::BambooSapling),
    ("BigDripleafBlock", &plants::BigDripleaf),
    ("BigDripleafStemBlock", &plants::BigDripleafStem),
    ("ChorusPlantBlock", &plants::ChorusPlant),
    ("ChorusFlowerBlock", &plants::ChorusFlower),
    ("HugeMushroomBlock", &plants::HugeMushroom),
    ("FlowerBedBlock", &plants::Petals),
    ("LeafLitterBlock", &plants::Petals),
    ("HangingMossBlock", &plants::HangingMoss),
    ("MossyCarpetBlock", &plants::MossCarpet),
    ("CeilingHangingSignBlock", &hanging::HangingSign),
    ("WallHangingSignBlock", &hanging::HangingSign),
    ("LadderBlock", &attached::Ladder),
    ("FaceAttachedHorizontalDirectionalBlock", &attached::OnFace),
    ("TripWireHookBlock", &attached::Ladder),
    ("LanternBlock", &attached::Lantern),
    ("BasePressurePlateBlock", &attached::OnTop),
    ("BaseRailBlock", &attached::Rail),
    ("RedStoneWireBlock", &attached::OnTop),
    ("DiodeBlock", &attached::Diode),
    ("CocoaBlock", &attached::Cocoa),
    ("SnowLayerBlock", &stack::Snow),
    ("CandleCakeBlock", &cake::Cake),
    ("AbstractCandleBlock", &stack::CANDLE),
    ("SeaPickleBlock", &stack::PICKLE),
    ("TurtleEggBlock", &stack::EGG),
    ("MultifaceBlock", &multiface::Multiface),
    ("VineBlock", &multiface::Vine),
    ("SnowyBlock", &grass::Snowy),
    ("CropBlock", &plant::OnBlock("minecraft:farmland")),
    ("StemBlock", &plant::OnBlock("minecraft:farmland")),
    ("NetherWartBlock", &plant::OnBlock("minecraft:soul_sand")),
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
    ("CrafterBlock", &facing::Crafter),
    ("HopperBlock", &facing::Hopper),
    ("JigsawBlock", &facing::Jigsaw),
    ("ObserverBlock", &facing::Observer),
    ("PistonBaseBlock", &facing::Piston),
    ("AnvilBlock", &facing::Anvil),
    ("ConcretePowderBlock", &falling::ConcretePowder),
    ("DragonEggBlock", &falling::Falling(5)),
    ("ScaffoldingBlock", &scaffolding::Scaffolding),
    ("BrushableBlock", &falling::Falling(2)),
    ("FallingBlock", &falling::Falling(2)),
    ("RodBlock", &facing::Clicked),
    ("AbstractCrystalClusterBlock", &facing::Clicked),
    ("ShulkerBoxBlock", &facing::Clicked),
    ("CampfireBlock", &campfire::Campfire),
    ("BeehiveBlock", &beehive::Beehive),
    ("CopperGolemStatueBlock", &statue::Statue),
    ("CreakingHeartBlock", &creaking::CreakingHeart),
    ("DriedGhastBlock", &ghast::DriedGhast),
    ("NetherPortalBlock", &portal::NetherPortal),
    ("EndPortalFrameBlock", &portal::EndPortalFrame),
    ("ComposterBlock", &composter::Composter),
    ("SpeleothemBlock", &speleothem::Speleothem),
    ("PotentSulfurBlock", &sulfur::PotentSulfur),
    ("AbstractCauldronBlock", &cauldron::Cauldron),
    ("CakeBlock", &cake::Cake),
];

/// The row of [`TABLE`] of each state.
pub(crate) fn by_state(states: &StateRegistry) -> ByState {
    ByState::new(states, |state| {
        TABLE.iter().position(|(c, _)| states.is_class(state, c))
    })
}

/// The class that picks the family of a state, and the family; `None` for a plain block.
pub(crate) fn of(rows: &ByState, state: State) -> Option<(&'static str, &'static dyn Family)> {
    TABLE.get(rows.row(state)?).copied()
}

/// Whether a neighbour update that turns `old` into `new` forms a block: lava that meets water
/// or blue ice, and concrete powder that meets water.
pub(crate) fn forms(w: &World<'_>, old: State, new: State) -> bool {
    let lava = w.name(old) == "minecraft:lava" && !w.same_block(old, new);
    let powder = w.name(old).strip_suffix("_powder");
    (lava && !w.flag(new, flag::AIR)) || powder == Some(w.name(new))
}
