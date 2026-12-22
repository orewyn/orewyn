//! Configured features: the type, its parsed config and `place`.

#[cfg(test)]
mod all_data_tests;
mod bamboo;
mod blob;
#[cfg(test)]
mod carved_tests;
mod chorus;
#[cfg(test)]
mod chorus_island_tests;
mod column;
mod coral;
mod crevasse;
mod disk;
mod end_gateway;
mod end_island;
mod end_platform;
mod end_spike;
#[cfg(test)]
mod end_spike_tests;
mod fossil;
mod geode;
mod ice;
mod iceberg;
mod lake;
mod magma;
mod multiface;
mod mushroom;
mod ore;
mod patch;
mod room;
mod root;
mod sculk;
mod select;
mod simple;
mod snow;
mod speleothem;
mod spike;
mod spring;
mod template;
mod vines;

use std::sync::Arc;

use serde_json::Value;

use super::library::{Library, PlacedFeature};
use super::provider::{bad, type_of};
use super::region::Region;
use crate::data::DataError;
use crate::random::WorldgenRandom;

/// What a feature places with: the region, the random source and the library.
pub struct Ctx<'a> {
    /// The blocks.
    pub region: &'a mut Region,
    /// The decoration random source.
    pub random: &'a mut WorldgenRandom,
    /// The data.
    pub lib: &'a Library,
}

/// A `ConfiguredFeature`.
pub enum Feature {
    /// `ore`.
    Ore(ore::Ore),
    /// `scattered_ore`.
    ScatteredOre(ore::Ore),
    /// `simple_block`.
    SimpleBlock(simple::SimpleBlock),
    /// `random_selector`, `simple_random_selector`, `random_boolean_selector`, `sequence`,
    /// `overlay`.
    Select(select::Select),
    /// `disk`.
    Disk(disk::Disk),
    /// `block_column`.
    Column(column::Column),
    /// `block_blob`.
    Blob(blob::Blob),
    /// `spring_feature`.
    Spring(spring::Spring),
    /// `lake`.
    Lake(Box<lake::Lake>),
    /// `vegetation_patch`, `waterlogged_vegetation_patch`.
    Patch(Box<patch::Patch>),
    /// `multiface_growth`.
    Multiface(Box<multiface::Multiface>),
    /// `vines`.
    Vines,
    /// `bamboo`.
    Bamboo(bamboo::Bamboo),
    /// `blue_ice`.
    BlueIce,
    /// `underwater_magma`.
    Magma(magma::Magma),
    /// `huge_brown_mushroom`, `huge_red_mushroom`.
    Mushroom(Box<mushroom::Mushroom>),
    /// `geode`.
    Geode(Box<geode::Geode>),
    /// `monster_room`.
    MonsterRoom,
    /// `root_system`.
    RootSystem(Box<root::RootSystem>),
    /// `freeze_top_layer`.
    FreezeTopLayer,
    /// `spike`.
    Spike(spike::Spike),
    /// `iceberg`.
    Iceberg(iceberg::Iceberg),
    /// `speleothem`.
    Speleothem(Box<speleothem::Single>),
    /// `speleothem_cluster`.
    Cluster(Box<speleothem::Cluster>),
    /// `large_speleothem`.
    Large(Box<speleothem::Large>),
    /// `coral_tree`.
    CoralTree(Arc<PlacedFeature>),
    /// `coral_claw`.
    CoralClaw(Arc<PlacedFeature>),
    /// `crevasse`.
    Crevasse(Box<crevasse::Crevasse>),
    /// `template`.
    Template(Box<template::TemplateFeature>),
    /// `fossil`.
    Fossil(Box<fossil::Fossil>),
    /// `sculk_patch`.
    SculkPatch(sculk::SculkPatch),
    /// `no_op`.
    NoOp,
    /// `chorus_plant`.
    ChorusPlant,
    /// `end_island`.
    EndIsland,
    /// `end_gateway`.
    EndGateway,
    /// `end_spike`.
    EndSpike(end_spike::EndSpike),
    /// `end_platform`.
    EndPlatform(end_platform::EndPlatform),
    /// A type that is not implemented yet: it places nothing.
    Unsupported(String),
}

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
            "end_gateway" => Self::EndGateway,
            "end_spike" => Self::EndSpike(end_spike::EndSpike::parse(lib, v)?),
            "end_platform" => Self::EndPlatform(end_platform::EndPlatform::parse(lib)?),
            "" => return Err(bad("feature without a type")),
            other => {
                lib.note_unsupported(other);
                Self::Unsupported(other.to_owned())
            }
        })
    }

    /// `place(level, generator, random, origin)`.
    pub fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        match self {
            Self::Ore(o) => o.place(ctx, origin),
            Self::ScatteredOre(o) => o.place_scattered(ctx, origin),
            Self::SimpleBlock(s) => s.place(ctx, origin),
            Self::Select(s) => s.place(ctx, origin),
            Self::Disk(f) => f.place(ctx, origin),
            Self::Column(f) => f.place(ctx, origin),
            Self::Blob(f) => f.place(ctx, origin),
            Self::Spring(f) => f.place(ctx, origin),
            Self::Lake(f) => f.place(ctx, origin),
            Self::Patch(f) => f.place(ctx, origin),
            Self::Multiface(f) => f.place(ctx, origin),
            Self::Vines => vines::place(ctx, origin),
            Self::Bamboo(f) => f.place(ctx, origin),
            Self::BlueIce => ice::place(ctx, origin),
            Self::Magma(f) => f.place(ctx, origin),
            Self::Mushroom(f) => f.place(ctx, origin),
            Self::Geode(f) => f.place(ctx, origin),
            Self::MonsterRoom => room::place(ctx, origin),
            Self::RootSystem(f) => f.place(ctx, origin),
            Self::FreezeTopLayer => snow::place(ctx, origin),
            Self::Spike(f) => f.place(ctx, origin),
            Self::Iceberg(f) => f.place(ctx, origin),
            Self::Speleothem(f) => f.place(ctx, origin),
            Self::Cluster(f) => f.place(ctx, origin),
            Self::Large(f) => f.place(ctx, origin),
            Self::CoralTree(part) => coral::tree(ctx, part, origin),
            Self::CoralClaw(part) => coral::claw(ctx, part, origin),
            Self::Crevasse(f) => f.place(ctx, origin),
            Self::Template(f) => f.place(ctx, origin),
            Self::Fossil(f) => f.place(ctx, origin),
            Self::SculkPatch(f) => f.place(ctx, origin),
            Self::NoOp => true,
            Self::ChorusPlant => chorus::place(ctx, origin),
            Self::EndIsland => end_island::place(ctx, origin),
            Self::EndGateway => end_gateway::place(ctx, origin),
            Self::EndSpike(s) => s.place(ctx, origin),
            Self::EndPlatform(p) => p.place(ctx, origin),
            Self::Unsupported(_) => false,
        }
    }
}
