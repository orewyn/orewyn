//! Typed bindings for the entry point that every plugin exports.

wasmtime::component::bindgen!({
    world: "extension",
    path: "../../wit",
});
