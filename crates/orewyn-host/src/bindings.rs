//! Typed bindings for the entry point that every plugin exports.

wasmtime::component::bindgen!({
    world: "plugin",
    path: "../../wit",
});
