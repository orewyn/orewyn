//! The exports of the block behaviour, which `export!` writes.

/// The export of the block behaviour, which the `block-plugin` world has.
#[cfg(orewyn_blocks)]
#[doc(hidden)]
#[macro_export]
macro_rules! __export_blocks {
    ($ty:ident) => {
        $crate::__export_blocks!(
            $ty,
            random_ticks RandomTick,
            scheduled_ticks Scheduled,
            neighbour_changes Neighbour,
            shapes Shape,
            placings Placed,
            removings Removed,
            block_events Event,
            entity_contacts Entity,
            moving_ticks Moving,
            block_entity_ticks EntityTick,
            visits Visit
        );
    };
    ($ty:ident, $($batch:ident $hook:ident),*) => {
        impl $crate::world::exports::orewyn::block::behaviour::Guest for $ty {
            $(
                fn $batch(
                    target: $crate::world::host::types::handles::WorldHandle,
                    seed: u64,
                    starts: $crate::__private::Vec<u64>,
                ) -> Result<(), $crate::__private::String> {
                    let hook = $crate::rt::blocks::Hook::$hook;
                    $crate::rt::blocks::batch(target, seed, hook, &starts)
                }
            )*
            fn weather_ticks(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                columns: $crate::__private::Vec<$crate::world::exports::orewyn::block::behaviour::WeatherColumn>,
            ) -> Result<(), $crate::__private::String> {
                $crate::rt::blocks::weather_ticks(target, seed, &columns)
            }
            fn minecart_ticks(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                carts: $crate::__private::Vec<$crate::world::exports::orewyn::block::behaviour::Minecart>,
            ) -> Result<
                $crate::__private::Vec<$crate::world::exports::orewyn::block::behaviour::MinecartState>,
                $crate::__private::String,
            > {
                $crate::rt::blocks::minecart_ticks(target, seed, &carts)
            }
            fn projectile_hit(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                strike: $crate::world::exports::orewyn::block::behaviour::ProjectileStrike,
            ) -> Result<
                $crate::world::exports::orewyn::block::behaviour::StrikeOutcome,
                $crate::__private::String,
            > {
                $crate::rt::blocks::projectile_hit(target, seed, strike)
            }
            fn bone_meal(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                at: u64,
            ) -> Result<bool, $crate::__private::String> {
                $crate::rt::blocks::bone_meal(target, seed, at)
            }
            fn grow_tree(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                at: u64,
            ) -> Result<bool, $crate::__private::String> {
                $crate::rt::blocks::grow_tree(target, seed, at)
            }
            fn lightning_strike(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                at: u64,
            ) -> Result<bool, $crate::__private::String> {
                $crate::rt::blocks::lightning_strike(target, seed, at)
            }
            fn build(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                at: u64,
                head: u32,
                player: Option<$crate::world::host::types::handles::PlayerHandle>,
            ) -> Result<bool, $crate::__private::String> {
                $crate::rt::blocks::build(target, seed, at, head, player)
            }
            fn step_ons(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                steps: $crate::__private::Vec<$crate::world::exports::orewyn::block::behaviour::Footstep>,
            ) -> Result<(), $crate::__private::String> {
                $crate::rt::blocks::step_ons(target, seed, steps)
            }
            fn fall_ons(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                falls: $crate::__private::Vec<$crate::world::exports::orewyn::block::behaviour::Footstep>,
            ) -> Result<(), $crate::__private::String> {
                $crate::rt::blocks::fall_ons(target, seed, falls)
            }
            fn douses(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                doused: $crate::__private::Vec<$crate::world::exports::orewyn::block::behaviour::Doused>,
            ) -> Result<(), $crate::__private::String> {
                $crate::rt::blocks::douses(target, seed, doused)
            }
            fn use_block(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                at: u64,
                player: $crate::world::host::types::handles::PlayerHandle,
                face: u8,
                cursor: (f32, f32, f32),
                off_hand: bool,
                item: $crate::__private::String,
            ) -> Result<
                Option<$crate::world::exports::orewyn::block::behaviour::ItemCost>,
                $crate::__private::String,
            > {
                let click = (player, face, cursor, off_hand);
                $crate::rt::blocks::use_block(target, seed, at, click, &item)
            }
            fn dispense(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                at: u64,
                facing: u8,
                item: $crate::__private::String,
            ) -> Result<
                Option<$crate::world::exports::orewyn::block::behaviour::DispenseAnswer>,
                $crate::__private::String,
            > {
                $crate::rt::blocks::dispense(target, seed, at, facing, &item)
            }
            fn dispense_answered(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                at: u64,
                facing: u8,
                item: $crate::__private::String,
                answer: Option<$crate::world::exports::orewyn::block::behaviour::DispenseAnswer>,
            ) -> Result<(), $crate::__private::String> {
                $crate::rt::blocks::dispense_answered(target, seed, (at, facing, &item), answer)
            }
            fn build_answered(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                at: u64,
                head: u32,
                taken: bool,
            ) -> Result<(), $crate::__private::String> {
                $crate::rt::blocks::build_answered(target, seed, at, head, taken)
            }
            fn compost(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                at: u64,
                item: $crate::__private::String,
            ) -> Result<bool, $crate::__private::String> {
                $crate::rt::blocks::compost(target, seed, at, &item)
            }
            fn hold_use(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                at: u64,
                player: $crate::world::host::types::handles::PlayerHandle,
                face: u8,
                cursor: (f32, f32, f32),
                off_hand: bool,
                item: $crate::__private::String,
            ) -> Result<u32, $crate::__private::String> {
                let click = (player, face, cursor, off_hand);
                $crate::rt::blocks::hold_use(target, seed, at, click, &item)
            }
            fn held_steps(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                uses: $crate::__private::Vec<$crate::world::exports::orewyn::block::behaviour::HeldUse>,
            ) -> Result<$crate::__private::Vec<u32>, $crate::__private::String> {
                $crate::rt::blocks::held_steps(target, seed, &uses)
            }
            fn held_ends(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                uses: $crate::__private::Vec<$crate::world::exports::orewyn::block::behaviour::HeldUse>,
            ) -> Result<(), $crate::__private::String> {
                $crate::rt::blocks::held_ends(target, seed, &uses)
            }
        }
        $crate::__export_stations!($ty);
    };
}

/// See the other definition: this world has no blocks to give behaviour.
#[cfg(not(orewyn_blocks))]
#[doc(hidden)]
#[macro_export]
macro_rules! __export_blocks {
    ($ty:ident) => {};
}

/// `#[orewyn::handlers]` calls it when a method is a block hook.
#[cfg(orewyn_blocks)]
#[doc(hidden)]
#[macro_export]
macro_rules! __require_blocks {
    () => {};
}

/// See the other definition: without the `block-plugin` world the host never calls the hook.
#[cfg(not(orewyn_blocks))]
#[doc(hidden)]
#[macro_export]
macro_rules! __require_blocks {
    () => {
        ::core::compile_error!(
            "a block hook such as #[orewyn::random_tick] needs the `block-plugin` world: in Cargo.toml set `features = [\"block-plugin\"]` on `orewyn`"
        );
    };
}
