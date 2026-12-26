//! A copy holds at most its memory limit, over all its memories and in each call.

use std::path::Path;

use wasmtime::Store;
use wasmtime::component::{Component, Linker, TypedFunc};

use super::{MemoryLimits, bind};
use crate::plugin::host::engine::HostEngine;

/// A store limited as a copy is, and the export of the component in it.
struct Limited {
    store: Store<MemoryLimits>,
    run: TypedFunc<(u32,), ()>,
}

impl Limited {
    fn call(&mut self, n: u32) -> wasmtime::Result<()> {
        self.run.call(&mut self.store, (n,))
    }
}

/// `component` with the limits of `memory_mib`. Its export `run` takes a `u32`, and its import
/// `take` takes a list of bytes as dynamic values.
fn run(component: &str, memory_mib: u32) -> wasmtime::Result<Limited> {
    let engine = HostEngine::new(1, Path::new(""))?;
    let component = Component::new(engine.engine(), component)?;
    let mut linker: Linker<MemoryLimits> = Linker::new(engine.engine());
    linker.root().func_new("take", |_, _, _, _| Ok(()))?;
    let mut store = Store::new(engine.engine(), MemoryLimits::new(memory_mib));
    bind(&mut store, |limits| limits);
    store.set_epoch_deadline(u64::MAX / 2);
    let instance = linker.instantiate(&mut store, &component)?;
    let run = instance.get_typed_func::<(u32,), ()>(&mut store, "run")?;
    Ok(Limited { store, run })
}

/// A component with two core modules, each with a memory of `pages` that `run` grows.
fn two_memories(pages: u32) -> String {
    format!(
        r#"(component
            (core module $a (memory (export "m") {pages}))
            (core module $b
              (memory {pages})
              (func (export "run") (param i32) local.get 0 memory.grow drop))
            (core instance (instantiate $a))
            (core instance $b (instantiate $b))
            (func (export "run") (param "pages" u32) (canon lift (core func $b "run"))))"#
    )
}

/// A component whose `run` passes a list of that many bytes to `take`.
const PASSES_A_LIST: &str = r#"(component
    (import "take" (func $take (param "data" (list u8))))
    (core module $mem (memory (export "m") 32))
    (core instance $mem (instantiate $mem))
    (core func $take (canon lower (func $take) (memory (core memory $mem "m"))))
    (core module $code
      (import "host" "take" (func $take (param i32 i32)))
      (func (export "run") (param i32) i32.const 0 local.get 0 call $take))
    (core instance $code (instantiate $code (with "host" (instance (export "take" (func $take))))))
    (func (export "run") (param "len" u32) (canon lift (core func $code "run"))))"#;

/// 64 KiB.
const PAGES_PER_MIB: u32 = 16;

#[test]
fn the_memories_of_a_copy_count_together() {
    let each = PAGES_PER_MIB * 3 / 4;
    assert!(run(&two_memories(each), 2).is_ok());
    assert!(
        run(&two_memories(each), 1).is_err(),
        "1.5 MiB in a limit of 1 MiB"
    );
}

#[test]
fn a_memory_grows_only_into_what_the_others_left() {
    let mut grow = run(&two_memories(PAGES_PER_MIB / 2), 2).expect("1 MiB fits");
    grow.call(PAGES_PER_MIB).expect("2 MiB fits");
    assert_eq!(grow.store.data().held, 2 << 20);
    grow.call(1).expect_err("over the limit");
}

#[test]
fn a_list_that_would_cost_more_than_the_limit_is_not_lifted() {
    let mut pass = run(PASSES_A_LIST, 2).expect("2 MiB of memory");
    pass.call(1024).expect("a small list");
    // 1 MiB of bytes is one value for each byte on the host, many times the limit.
    pass.call(1 << 20).expect_err("refused before the lift");
}

#[test]
fn one_component_takes_no_more_than_its_share_of_the_pool() {
    let engine = HostEngine::new(1, Path::new("")).expect("an engine");
    let memories = |n: usize| {
        let module = "(core module $m (memory 1))";
        let instances = "(core instance (instantiate $m))".repeat(n);
        Component::new(engine.engine(), format!("(component {module} {instances})"))
    };
    memories(2).expect("a share");
    memories(3).expect_err("more than a share");
}
