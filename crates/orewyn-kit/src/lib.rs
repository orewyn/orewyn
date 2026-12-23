//! Preview: this API changes before 0.7.3.
//!
//! Pure helpers for orewyn plugins, re-exported by the SDK as `orewyn::kit`.
//! A helper computes and never calls the host: it turns a centre, a radius,
//! a string or a tick into positions, points or a yes or no. The same input
//! gives the same output, in a documented order, on every instance.
//!
//! | Module | What it gives |
//! |---|---|
//! | [`blueprint`] | A build as data, to bake a world into a plugin |
//! | [`geom`] | `BlockPos`, `Vec3`, `Facing` |
//! | [`npc`] | A player NPC as data: name, skin, place, pose |
//! | [`shapes`] | Block positions of cuboids, spheres, cylinders, circles and lines |
//! | [`patterns`] | Points for particle effects: circles, helices, lines, spheres, polygons |
//! | [`schematic`] | Read Sponge schematics (`.schem`, versions 2 and 3) |
//! | [`blocktext`] | Text to blocks: a string in a bitmap font on a wall or a floor |
//! | [`cooldowns`] | Cooldowns and rate limits in ticks |
//! | [`fx`] | Animated particle effects: layers, keyframes, gradients, presets |
//!
//! ```
//! use orewyn_kit::geom::BlockPos;
//! use orewyn_kit::shapes::{self, Fill};
//!
//! let ball = shapes::sphere(BlockPos::new(0, 64, 0), 1.0, Fill::Solid)?;
//! assert_eq!(ball.len(), 7);
//! # Ok::<(), orewyn_kit::shapes::TooLarge>(())
//! ```
#![no_std]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

extern crate alloc;

pub mod blocktext;
pub mod blueprint;
pub mod cooldowns;
pub mod fx;
pub mod geom;
mod hash;
pub mod npc;
pub mod patterns;
pub mod schematic;
pub mod shapes;
