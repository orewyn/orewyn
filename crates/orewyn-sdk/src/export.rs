//! The macros that write the exports of a plugin component. They are
//! public because the plugin macros expand to them; plugin code does not
//! call them.

mod blocks;

/// Writes the exports of the hooks that this world has: state save and restore for `stateful-world-plugin`, nothing for the other worlds.
#[cfg(orewyn_stateful)]
#[doc(hidden)]
#[macro_export]
macro_rules! __export_hooks {
    ($ty:ident) => {
        impl $crate::world::exports::orewyn::lifecycle::state::Guest for $ty {
            fn save() -> Result<
                $crate::__private::Vec<$crate::world::exports::orewyn::lifecycle::state::Entry>,
                $crate::__private::String,
            > {
                $crate::rt::saved::save()
            }
            fn restore(
                from_version: $crate::__private::String,
                entries: $crate::__private::Vec<
                    $crate::world::exports::orewyn::lifecycle::state::Entry,
                >,
            ) -> Result<(), $crate::__private::String> {
                $crate::rt::saved::restore(&from_version, entries)
            }
        }
    };
}

/// `#[orewyn::handlers]` calls it when a method is a save or restore hook: the
/// `stateful-world-plugin` world has them.
#[cfg(orewyn_stateful)]
#[doc(hidden)]
#[macro_export]
macro_rules! __require_hooks {
    () => {};
}

/// See the other definition: without the hooks in the world, the host never calls the method
/// and the state is lost without a word, so it is an error.
#[cfg(not(orewyn_stateful))]
#[doc(hidden)]
#[macro_export]
macro_rules! __require_hooks {
    () => {
        ::core::compile_error!(
            "save and restore hooks need the `stateful-world-plugin` world: in Cargo.toml set `features = [\"stateful-world-plugin\"]` on orewyn"
        );
    };
}

/// See the other definition: this world has no hooks.
#[cfg(not(orewyn_stateful))]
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
            fn start() -> Result<(), $crate::__private::String> {
                $crate::rt::start()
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
            "#[orewyn::command] needs the `world-plugin` world: in Cargo.toml set `features = [\"world-plugin\"]` on orewyn (or `stateful-world-plugin`)"
        );
    };
}
