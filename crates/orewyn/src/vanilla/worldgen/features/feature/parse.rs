//! Reading a configured feature from its data.

use serde_json::Value;

use super::{
    Feature, bamboo, blob, column, crevasse, disk, end_platform, end_spike, fossil, geode, iceberg,
    lake, magma, multiface, mushroom, nether, ore, patch, pile, root, sculk, select, simple,
    speleothem, spike, spring, template, tree,
};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::provider::{bad, type_of};

impl Feature {
    /// Reads a configured feature.
    ///
    /// # Errors
    /// For a malformed config.
    pub fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        let ty = type_of(v);
        Ok(match ty {
            "ore" => Self::Ore(ore::Ore::parse(lib, v)?),
            "scattered_ore" => Self::ScatteredOre(ore::Ore::parse(lib, v)?),
            "simple_block" => Self::SimpleBlock(simple::SimpleBlock::parse(lib, v)?),
            "random_selector"
            | "weighted_random_selector"
            | "simple_random_selector"
            | "random_boolean_selector"
            | "sequence"
            | "overlay" => Self::Select(select::Select::parse(lib, ty, v)?),
            "disk" => Self::Disk(disk::Disk::parse(lib, v)?),
            "block_pile" => Self::Pile(pile::BlockPile::parse(lib, v)?),
            "block_column" => Self::Column(column::Column::parse(lib, v)?),
            "block_blob" => Self::Blob(blob::Blob::parse(lib, v)?),
            "spring_feature" => Self::Spring(spring::Spring::parse(lib, v)?),
            "lake" => Self::Lake(Box::new(lake::Lake::parse(lib, v)?)),
            "vegetation_patch" | "waterlogged_vegetation_patch" => {
                Self::Patch(Box::new(patch::Patch::parse(lib, ty, v)?))
            }
            "multiface_growth" => Self::Multiface(Box::new(multiface::Multiface::parse(lib, v)?)),
            "vines" => Self::Vines,
            "bamboo" => Self::Bamboo(bamboo::Bamboo::parse(v)?),
            "blue_ice" => Self::BlueIce,
            "underwater_magma" => Self::Magma(magma::Magma::parse(v)?),
            "huge_brown_mushroom" | "huge_red_mushroom" => {
                Self::Mushroom(Box::new(mushroom::Mushroom::parse(lib, ty, v)?))
            }
            "geode" => Self::Geode(Box::new(geode::Geode::parse(lib, v)?)),
            "monster_room" => Self::MonsterRoom,
            "root_system" => Self::RootSystem(Box::new(root::RootSystem::parse(lib, v)?)),
            "freeze_top_layer" => Self::FreezeTopLayer,
            "spike" => Self::Spike(spike::Spike::parse(lib, v)?),
            "iceberg" => Self::Iceberg(iceberg::Iceberg::parse(lib, v)?),
            "speleothem" => Self::Speleothem(Box::new(speleothem::Single::parse(lib, v)?)),
            "speleothem_cluster" => Self::Cluster(Box::new(speleothem::Cluster::parse(lib, v)?)),
            "large_speleothem" => Self::Large(Box::new(speleothem::Large::parse(lib, v)?)),
            "coral_tree" => Self::CoralTree(lib.placed_from(&v["feature"])?),
            "coral_claw" => Self::CoralClaw(lib.placed_from(&v["feature"])?),
            "crevasse" => Self::Crevasse(Box::new(crevasse::Crevasse::parse(lib, v)?)),
            "template" => Self::Template(Box::new(template::TemplateFeature::parse(lib, v)?)),
            "fossil" => Self::Fossil(Box::new(fossil::Fossil::parse(lib, v)?)),
            "sculk_patch" => Self::SculkPatch(sculk::SculkPatch::parse(lib, v)?),
            "no_op" => Self::NoOp,
            "chorus_plant" => Self::ChorusPlant,
            "end_island" => Self::EndIsland,
            "end_gateway" => Self::EndGateway(super::end_gateway::EndGateway::parse(v)?),
            "end_spike" => Self::EndSpike(end_spike::EndSpike::parse(lib, v)?),
            "end_platform" => Self::EndPlatform(end_platform::EndPlatform::parse(lib)?),
            "fallen_tree" => Self::FallenTree(Box::new(tree::Fallen::parse(lib, v)?)),
            "tree" => Self::Tree(Box::new(tree::Tree::parse(lib, v)?)),
            "" => return Err(bad("feature without a type")),
            other => {
                if let Some(nether) = nether::Nether::parse(lib, other, v)? {
                    return Ok(Self::Nether(Box::new(nether)));
                }
                lib.note_unsupported(other);
                Self::Unsupported(other.to_owned())
            }
        })
    }
}
