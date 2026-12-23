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
mod mossy;
mod multiface;
mod mushroom;
mod nether;
mod ore;
mod parse;
mod patch;
mod pile;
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
pub(crate) mod tree;
mod vines;

pub(super) use mossy::{has_faces as mossy_has_faces, updated as mossy_updated};
pub(crate) use room::reorient as reorient_chest;

use std::sync::Arc;

use super::library::{Library, PlacedFeature};
use super::region::Region;
use crate::worldgen::random::WorldgenRandom;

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
    /// `block_pile`.
    Pile(pile::BlockPile),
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
    /// The types of the Nether biomes.
    Nether(Box<nether::Nether>),
    /// `chorus_plant`.
    ChorusPlant,
    /// `end_island`.
    EndIsland,
    /// `end_gateway`.
    EndGateway(end_gateway::EndGateway),
    /// `end_spike`.
    EndSpike(end_spike::EndSpike),
    /// `end_platform`.
    EndPlatform(end_platform::EndPlatform),
    /// `tree`.
    Tree(Box<tree::Tree>),
    /// `fallen_tree`.
    FallenTree(Box<tree::Fallen>),
    /// A type that is not implemented yet: it places nothing.
    Unsupported(String),
}

impl Feature {
    /// `place(level, generator, random, origin)`.
    pub fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        match self {
            Self::Ore(o) => o.place(ctx, origin),
            Self::ScatteredOre(o) => o.place_scattered(ctx, origin),
            Self::SimpleBlock(s) => s.place(ctx, origin),
            Self::Select(s) => s.place(ctx, origin),
            Self::Disk(f) => f.place(ctx, origin),
            Self::Pile(f) => f.place(ctx, origin),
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
            Self::Nether(f) => f.place(ctx, origin),
            Self::ChorusPlant => chorus::place(ctx, origin),
            Self::EndIsland => end_island::place(ctx, origin),
            Self::EndGateway(f) => f.place(ctx, origin),
            Self::EndSpike(s) => s.place(ctx, origin),
            Self::EndPlatform(p) => p.place(ctx, origin),
            Self::Tree(t) => t.place(ctx, origin),
            Self::FallenTree(t) => t.place(ctx, origin),
            Self::Unsupported(_) => false,
        }
    }
}
