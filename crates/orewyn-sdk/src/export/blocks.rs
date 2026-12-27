//! The exports of the block behaviour, which `export!` writes.

/// The export of the block behaviour, which the `block-plugin` world has.
#[cfg(orewyn_blocks)]
#[doc(hidden)]
#[macro_export]
macro_rules! __export_blocks {
    ($ty:ident) => {
        impl $crate::world::exports::orewyn::block::behaviour::Guest for $ty {
            fn random_ticks(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                starts: $crate::__private::Vec<u64>,
            ) -> Result<(), $crate::__private::String> {
                $crate::rt::blocks::batch(
                    target,
                    seed,
                    $crate::rt::blocks::Hook::RandomTick,
                    &starts,
                )
            }
            fn scheduled_ticks(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                starts: $crate::__private::Vec<u64>,
            ) -> Result<(), $crate::__private::String> {
                $crate::rt::blocks::batch(
                    target,
                    seed,
                    $crate::rt::blocks::Hook::Scheduled,
                    &starts,
                )
            }
            fn neighbour_changes(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                starts: $crate::__private::Vec<u64>,
            ) -> Result<(), $crate::__private::String> {
                $crate::rt::blocks::batch(
                    target,
                    seed,
                    $crate::rt::blocks::Hook::Neighbour,
                    &starts,
                )
            }
            fn shapes(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                starts: $crate::__private::Vec<u64>,
            ) -> Result<(), $crate::__private::String> {
                $crate::rt::blocks::batch(target, seed, $crate::rt::blocks::Hook::Shape, &starts)
            }
            fn placings(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                starts: $crate::__private::Vec<u64>,
            ) -> Result<(), $crate::__private::String> {
                $crate::rt::blocks::batch(target, seed, $crate::rt::blocks::Hook::Placed, &starts)
            }
            fn removings(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                starts: $crate::__private::Vec<u64>,
            ) -> Result<(), $crate::__private::String> {
                $crate::rt::blocks::batch(target, seed, $crate::rt::blocks::Hook::Removed, &starts)
            }
            fn block_events(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                starts: $crate::__private::Vec<u64>,
            ) -> Result<(), $crate::__private::String> {
                $crate::rt::blocks::batch(target, seed, $crate::rt::blocks::Hook::Event, &starts)
            }
            fn entity_contacts(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                starts: $crate::__private::Vec<u64>,
            ) -> Result<(), $crate::__private::String> {
                $crate::rt::blocks::batch(target, seed, $crate::rt::blocks::Hook::Entity, &starts)
            }
            fn use_block(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                at: u64,
                player: $crate::world::host::types::handles::PlayerHandle,
                face: u8,
                off_hand: bool,
                item: $crate::__private::String,
            ) -> Result<bool, $crate::__private::String> {
                $crate::rt::blocks::use_block(target, seed, at, player, face, off_hand, &item)
            }
        }
        impl $crate::world::exports::orewyn::block::station::Guest for $ty {
            fn smelt(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                at: u64,
                input: $crate::__private::Vec<u8>,
            ) -> Result<
                Option<$crate::world::exports::orewyn::block::station::Smelted>,
                $crate::__private::String,
            > {
                $crate::rt::station::smelt(target, seed, at, &input)
            }
            fn brew(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                at: u64,
                ingredient: $crate::__private::Vec<u8>,
                bottles: $crate::__private::Vec<u8>,
            ) -> Result<
                Option<$crate::world::exports::orewyn::block::station::Brewed>,
                $crate::__private::String,
            > {
                $crate::rt::station::brew(target, seed, at, &ingredient, &bottles)
            }
            fn offers(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                at: u64,
                player: $crate::world::host::types::handles::PlayerHandle,
                item: $crate::__private::Vec<u8>,
                enchanting: u32,
            ) -> Result<
                $crate::__private::Vec<
                    Option<$crate::world::exports::orewyn::block::station::Offer>,
                >,
                $crate::__private::String,
            > {
                $crate::rt::station::offers(target, seed, at, player, &item, enchanting)
            }
            fn smith(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                at: u64,
                items: $crate::__private::Vec<u8>,
            ) -> Result<Option<$crate::__private::Vec<u8>>, $crate::__private::String> {
                $crate::rt::station::smith(target, seed, at, &items)
            }
            fn forge(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                at: u64,
                player: $crate::world::host::types::handles::PlayerHandle,
                creative: bool,
                input: $crate::__private::Vec<u8>,
                addition: $crate::__private::Vec<u8>,
                name: $crate::__private::String,
            ) -> Result<
                Option<$crate::world::exports::orewyn::block::station::Forged>,
                $crate::__private::String,
            > {
                $crate::rt::station::forge(
                    target, seed, at, player, creative, &input, &addition, name,
                )
            }
            fn grind(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                at: u64,
                items: $crate::__private::Vec<u8>,
            ) -> Result<
                Option<$crate::world::exports::orewyn::block::station::Ground>,
                $crate::__private::String,
            > {
                $crate::rt::station::grind(target, seed, at, &items)
            }
            fn weave(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                at: u64,
                items: $crate::__private::Vec<u8>,
                pattern: $crate::__private::String,
            ) -> Result<Option<$crate::__private::Vec<u8>>, $crate::__private::String> {
                $crate::rt::station::weave(target, seed, at, &items, &pattern)
            }
            fn chart(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                at: u64,
                items: $crate::__private::Vec<u8>,
            ) -> Result<
                Option<$crate::world::exports::orewyn::block::station::Charted>,
                $crate::__private::String,
            > {
                $crate::rt::station::chart(target, seed, at, &items)
            }
            fn beacon(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                at: u64,
                layers: u8,
                primary: Option<$crate::__private::String>,
                secondary: Option<$crate::__private::String>,
                players: $crate::__private::Vec<
                    $crate::world::exports::orewyn::block::station::Nearby,
                >,
            ) -> Result<
                $crate::__private::Vec<$crate::world::exports::orewyn::block::station::Gift>,
                $crate::__private::String,
            > {
                let beacon = $crate::blocks::Beacon {
                    layers,
                    primary,
                    secondary,
                };
                $crate::rt::station::beacon(target, seed, at, &beacon, &players)
            }
            fn conduit(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                at: u64,
                frame: u8,
                players: $crate::__private::Vec<
                    $crate::world::exports::orewyn::block::station::Nearby,
                >,
            ) -> Result<
                $crate::__private::Vec<$crate::world::exports::orewyn::block::station::Gift>,
                $crate::__private::String,
            > {
                $crate::rt::station::conduit(target, seed, at, frame, &players)
            }
        }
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
            "a block hook such as #[orewyn::random_tick] needs the `block-plugin` world: in Cargo.toml set `features = [\"block-plugin\"]` on orewyn"
        );
    };
}
