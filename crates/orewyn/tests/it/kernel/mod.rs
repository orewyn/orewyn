//! The tests of the kernel that need a vanilla provider, which is above `orewyn-kernel`.
//! The others are in `crates/orewyn-kernel/tests/it`.

mod circuit_regions;
#[path = "../../../../orewyn-kernel/tests/it/common/combat_data.rs"]
mod combat_data;
#[path = "../../../../orewyn-kernel/tests/it/common/mod.rs"]
mod common;
mod path_vanilla;
mod rays_vanilla;
mod real_clock;
mod replay_full_queue;
