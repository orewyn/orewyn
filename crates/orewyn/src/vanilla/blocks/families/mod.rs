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

/// The row of [`TABLE`] of each state, or its length for a plain block: the classes of a block
/// are compared by name once, when the data is read, and not on every call.
pub(crate) struct ByState(Vec<u8>);

/// No row: the block is plain.
const PLAIN: u8 = u8::MAX;

impl ByState {
    pub fn new(states: &StateRegistry) -> Self {
        let mut rows: Vec<u8> = Vec::with_capacity(states.len());
        let mut block = None;
        let mut row = PLAIN;
        for state in 0..states.len() {
            let state = State::try_from(state).unwrap_or(State::MAX);
            // The states of a block follow each other.
            let of = states.block_index(state);
            if block != Some(of) {
                block = Some(of);
                let at = TABLE.iter().position(|(c, _)| states.is_class(state, c));
                row = at.and_then(|i| u8::try_from(i).ok()).unwrap_or(PLAIN);
            }
            rows.push(row);
        }
        Self(rows)
    }

    /// The class that picks the family of a state, and the family.
    pub fn of(&self, state: State) -> Option<(&'static str, &'static dyn Family)> {
        let row = *self.0.get(state as usize)?;
        TABLE.get(usize::from(row)).copied()
    }
}

/// Whether a neighbour update that turns `old` into `new` forms a block: lava that meets water
/// or blue ice, and concrete powder that meets water.
pub(crate) fn forms(w: &World<'_>, old: State, new: State) -> bool {
    let lava = w.name(old) == "minecraft:lava" && !w.same_block(old, new);
    let powder = w.name(old).strip_suffix("_powder");
    (lava && !w.flag(new, flag::AIR)) || powder == Some(w.name(new))
}
