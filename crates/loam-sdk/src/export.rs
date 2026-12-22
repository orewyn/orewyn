//! The macros that write the exports of a plugin component. They are
//! public because the plugin macros expand to them; plugin code does not
//! call them.

/// Writes the exports of the hooks that this world has: region hooks and
/// state save and restore for `scoped-plugin`, nothing for the other worlds.
#[cfg(loam_scoped)]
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
        impl $crate::world::exports::loam::lifecycle::state::Guest for $ty {
            fn save() -> Result<
                $crate::__private::Vec<$crate::world::exports::loam::lifecycle::state::Entry>,
                $crate::__private::String,
            > {
                $crate::rt::scoped::save()
            }
            fn restore(
                from_version: $crate::__private::String,
                entries: $crate::__private::Vec<
                    $crate::world::exports::loam::lifecycle::state::Entry,
                >,
            ) -> Result<(), $crate::__private::String> {
                $crate::rt::scoped::restore(&from_version, entries)
            }
        }
    };
}

/// `#[loam::handlers]` calls it when a method is a save, restore, merge or split hook: the
/// `scoped-plugin` world has them.
#[cfg(loam_scoped)]
#[doc(hidden)]
#[macro_export]
macro_rules! __require_hooks {
    () => {};
}

/// See the other definition: without the hooks in the world, the host never calls the method
/// and the state is lost without a word, so it is an error.
#[cfg(not(loam_scoped))]
#[doc(hidden)]
#[macro_export]
macro_rules! __require_hooks {
    () => {
        ::core::compile_error!(
            "save, restore, merge and split hooks need the `scoped-plugin` world: in Cargo.toml set `features = [\"scoped-plugin\"]` on loam (a plugin with its own WIT also needs a scope beyond instance in `[plugin.scaling] safe`)"
        );
    };
}

/// See the other definition: this world has no hooks.
#[cfg(not(loam_scoped))]
#[doc(hidden)]
#[macro_export]
macro_rules! __export_hooks {
    ($ty:ident) => {};
}

/// Exports the plugins of a crate: the entry point, the hooks of the world
/// and the component's exports. `#[loam::plugin]` calls it for a crate of one
/// plugin; a crate of several calls it once, with every plugin type.
///
/// ```ignore
/// loam::export!(Shop, Bank);
/// ```
#[macro_export]
macro_rules! export {
    ($($plugin:ty),+ $(,)?) => {
        #[doc(hidden)]
        pub struct __LoamExports;

        impl $crate::world::exports::loam::plugin::entry::Guest for __LoamExports {
            fn init(id: $crate::__private::String) -> Result<$crate::world::loam::plugin::types::Requirements, $crate::__private::String> {
                const DEFS: &[$crate::rt::PluginDef] = &[$($crate::rt::PluginDef::of::<$plugin>(
                    <$plugin as $crate::manifest::Declared>::READS,
                    <$plugin as $crate::manifest::Declared>::CONTRACTS,
                )),+];
                $crate::rt::init(DEFS, &id)
            }
            fn start(context: $crate::world::loam::plugin::types::ScopeContext) -> Result<(), $crate::__private::String> {
                $crate::rt::start(context)
            }
            fn tick(input: $crate::world::loam::plugin::types::TickInput) -> Result<$crate::world::loam::plugin::types::TickOutput, $crate::__private::String> {
                $crate::rt::tick(input)
            }
        }

        $crate::__export_hooks!(__LoamExports);
        $crate::world::export!(__LoamExports with_types_in $crate::world);
    };
}

/// `#[loam::handlers]` calls it when a method is a `#[loam::command]`: the reply to the
/// player is a host call of `world-plugin`.
#[cfg(loam_worlds)]
#[doc(hidden)]
#[macro_export]
macro_rules! __require_commands {
    () => {};
}

/// See the other definition: this world has no way to answer a player.
#[cfg(not(loam_worlds))]
#[doc(hidden)]
#[macro_export]
macro_rules! __require_commands {
    () => {
        ::core::compile_error!(
            "#[loam::command] needs the `world-plugin` world: in Cargo.toml set `features = [\"world-plugin\"]` on loam (or `scoped-plugin`)"
        );
    };
}
