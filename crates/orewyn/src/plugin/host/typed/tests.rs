use std::path::Path;

use wasmtime::component::Component;
use wasmtime::component::types::ComponentItem;

use super::invoker;
use crate::plugin::host::engine::HostEngine;

/// `generate` of `wit/deps/orewyn-world-gen/api.wit`: without static types every byte of a
/// chunk is a value of its own.
const GENERATE: &str = r#"(component
  (type $handle' (record (field "slot" u32) (field "generation" u32)))
  (import "world-handle" (type $handle (eq $handle')))
  (type $bytes (list u8))
  (import "generate" (func
    (param "target" $handle) (param "about" $bytes) (param "chunk" $bytes)
    (param "status" u8) (param "neighbours" $bytes)
    (result (result $bytes (error string))))))"#;

#[test]
fn a_generator_step_has_static_types() {
    let engine = HostEngine::new(1, Path::new("")).expect("an engine");
    let component = Component::new(engine.engine(), GENERATE).expect("compiles");
    let generate = component
        .component_type()
        .imports(engine.engine())
        .find_map(|(_, item)| match item.ty {
            ComponentItem::ComponentFunc(function) => Some(function),
            _ => None,
        })
        .expect("the function");
    assert!(invoker(&generate).is_some());
}
