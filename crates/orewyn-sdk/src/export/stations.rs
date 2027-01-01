//! The export of the stations, which `__export_blocks!` writes.

/// The export of `orewyn:block/station`, which the `block-plugin` world has.
#[cfg(orewyn_blocks)]
#[doc(hidden)]
#[macro_export]
macro_rules! __export_stations {
    ($ty:ident) => {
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
            fn craft(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                grid: $crate::__private::Vec<u8>,
                width: u8,
            ) -> Result<
                Option<$crate::world::exports::orewyn::block::station::Crafted>,
                $crate::__private::String,
            > {
                $crate::rt::station::craft(target, seed, &grid, width)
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
            fn fill_loot(
                target: $crate::world::host::types::handles::WorldHandle,
                seed: u64,
                at: u64,
                vehicle: Option<$crate::__private::String>,
                opener: Option<$crate::world::host::types::handles::PlayerHandle>,
                asked: $crate::world::exports::orewyn::block::station::ContainerLoot,
            ) -> Result<
                Option<$crate::world::exports::orewyn::block::station::ContainerLoot>,
                $crate::__private::String,
            > {
                $crate::rt::station::fill_loot(target, seed, at, vehicle, opener, asked)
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
