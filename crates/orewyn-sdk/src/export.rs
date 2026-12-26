//! The macros that write the exports of a plugin component. They are
//! public because the plugin macros expand to them; plugin code does not
//! call them.

/// Writes the exports of the hooks that this world has: region hooks and
/// state save and restore for `scoped-plugin`, nothing for the other worlds.
#[cfg(orewyn_scoped)]
#[doc(hidden)]
#[macro_export]
macro_rules! __export_hooks {
    ($ty:ident) => {
        impl $crate::world::exports::host::scope::region_hooks::Guest for $ty {
            fn merge_out() -> Result<$crate::__private::Vec<u8>, $crate::__private::String> {
                $crate::rt::scoped::merge_out()
            }
            fn merge_in(
                source: u64,
                state: $crate::__private::Vec<u8>,
            ) -> Result<(), $crate::__private::String> {
                $crate::rt::scoped::merge_in(source, &state)
            }
            fn split_out(
                target: u64,
                sections: $crate::__private::Vec<u8>,
            ) -> Result<$crate::__private::Vec<u8>, $crate::__private::String> {
                $crate::rt::scoped::split_out(target, &sections)
            }
            fn split_in(
                source: u64,
                state: $crate::__private::Vec<u8>,
            ) -> Result<(), $crate::__private::String> {
                $crate::rt::scoped::split_in(source, &state)
            }
        }
        impl $crate::world::exports::orewyn::lifecycle::state::Guest for $ty {
            fn save() -> Result<
                $crate::__private::Vec<$crate::world::exports::orewyn::lifecycle::state::Entry>,
                $crate::__private::String,
            > {
                $crate::rt::scoped::save()
            }
            fn restore(
                from_version: $crate::__private::String,
                entries: $crate::__private::Vec<
                    $crate::world::exports::orewyn::lifecycle::state::Entry,
                >,
            ) -> Result<(), $crate::__private::String> {
                $crate::rt::scoped::restore(&from_version, entries)
            }
        }
    };
}

/// `#[orewyn::handlers]` calls it when a method is a save, restore, merge or split hook: the
/// `scoped-plugin` world has them.
#[cfg(orewyn_scoped)]
#[doc(hidden)]
#[macro_export]
macro_rules! __require_hooks {
    () => {};
}

/// See the other definition: without the hooks in the world, the host never calls the method
/// and the state is lost without a word, so it is an error.
#[cfg(not(orewyn_scoped))]
#[doc(hidden)]
#[macro_export]
macro_rules! __require_hooks {
    () => {
        ::core::compile_error!(
            "save, restore, merge and split hooks need the `scoped-plugin` world: in Cargo.toml set `features = [\"scoped-plugin\"]` on orewyn (a plugin with its own WIT also needs a scope beyond instance in `[plugin.scaling] safe`)"
        );
    };
}

/// See the other definition: this world has no hooks.
#[cfg(not(orewyn_scoped))]
#[doc(hidden)]
#[macro_export]
macro_rules! __export_hooks {
    ($ty:ident) => {};
}

/// Exports the plugins of a crate: the entry point, the hooks of the world
/// and the component's exports. `#[orewyn::plugin]` calls it for a crate of one
/// plugin; a crate of several calls it once, with every plugin type.
///
/// ```ignore
/// orewyn::export!(Shop, Bank);
/// ```
#[macro_export]
macro_rules! export {
    ($($plugin:ty),+ $(,)?) => {
        #[doc(hidden)]
        pub struct __OrewynExports;

        impl $crate::world::exports::orewyn::plugin::entry::Guest for __OrewynExports {
            fn init(id: $crate::__private::String) -> Result<$crate::world::orewyn::plugin::types::Requirements, $crate::__private::String> {
                const DEFS: &[$crate::rt::PluginDef] = &[$($crate::rt::PluginDef::of::<$plugin>(
                    <$plugin as $crate::manifest::Declared>::READS,
                    <$plugin as $crate::manifest::Declared>::CONTRACTS,
                )),+];
                $crate::rt::init(DEFS, &id)
            }
            fn start(context: $crate::world::orewyn::plugin::types::ScopeContext) -> Result<(), $crate::__private::String> {
                $crate::rt::start(context)
            }
            fn tick(input: $crate::world::orewyn::plugin::types::TickInput) -> Result<$crate::world::orewyn::plugin::types::TickOutput, $crate::__private::String> {
                $crate::rt::tick(input)
            }
        }

        $crate::__export_hooks!(__OrewynExports);
        $crate::__export_blocks!(__OrewynExports);
        $crate::world::export!(__OrewynExports with_types_in $crate::world);
    };
}

/// `#[orewyn::handlers]` calls it when a method is a `#[orewyn::command]`: the reply to the
/// player is a host call of `world-plugin`.
#[cfg(orewyn_worlds)]
#[doc(hidden)]
#[macro_export]
macro_rules! __require_commands {
    () => {};
}

/// See the other definition: this world has no way to answer a player.
#[cfg(not(orewyn_worlds))]
#[doc(hidden)]
#[macro_export]
macro_rules! __require_commands {
    () => {
        ::core::compile_error!(
            "#[orewyn::command] needs the `world-plugin` world: in Cargo.toml set `features = [\"world-plugin\"]` on orewyn (or `scoped-plugin`)"
        );
    };
}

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
                ticks: $crate::__private::Vec<u64>,
            ) -> Result<(), $crate::__private::String> {
                $crate::rt::blocks::random_ticks(target, seed, &ticks)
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
            "#[orewyn::random_tick] needs the `block-plugin` world: in Cargo.toml set `features = [\"block-plugin\"]` on orewyn"
        );
    };
}
