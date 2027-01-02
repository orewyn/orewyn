//! A plugin gets the functions of the contracts that it asked for, and no others.

use std::path::Path;
use std::sync::Arc;

use crate::kernel::{SharedHandles, WorldLimits, Worlds};
use crate::plugin::Manifest;
use crate::plugin::contracts::{ContractError, Registry, Value};
use wasmtime::component::Component;

use super::{build, check};
use crate::plugin::host::HostServices;
use crate::plugin::host::ctx::Caller;
use crate::plugin::host::engine::HostEngine;
use crate::plugin::host::host_api;

fn worlds(handles: &SharedHandles) -> Arc<Worlds> {
    let limits = WorldLimits {
        max_worlds: 1,
        entities: 1024,
    };
    Arc::new(Worlds::new(
        handles.clone(),
        "orewyn:world".to_owned(),
        limits,
    ))
}

/// Links a component that imports one function of a contract, for a plugin that was given
/// the permission of that contract alone.
fn link(contract: &str, function: &str) -> Result<(), String> {
    let text = format!(
        r#"(component (import "{contract}@0.1.0" (instance (export "{function}" (func (result (result)))))))"#
    );
    let engine = HostEngine::new(1, Path::new("")).expect("an engine");
    let component = Component::new(engine.engine(), text).expect("compiles");
    let manifest = Manifest::parse(&format!(
        "id = \"test:reader\"\nversion = \"1.0.0\"\n[permissions]\nrequest = [\"{contract}\"]\n"
    ))
    .expect("a manifest");
    let handles = SharedHandles::new();
    let worlds = worlds(&handles);
    let registry = Arc::new(Registry::new(Arc::new(handles)));
    let services = Arc::new(HostServices::default());
    let imports = check::imports(engine.engine(), &component)?;
    check::allowed(&imports, &manifest)?;
    build(
        engine.engine(),
        &component,
        &manifest,
        &registry,
        &worlds,
        &services,
    )
    .map(drop)
}

#[test]
fn a_function_that_the_contract_has_links() {
    link("host:entities/read", "entity").expect("links");
}

#[test]
fn an_import_with_a_function_that_the_contract_lacks_is_refused() {
    for (contract, function) in [
        ("host:entities/read", "spawn"),
        ("host:settings/read", "add"),
        ("host:data/read", "set-world"),
        ("host:placeholders/read", "set"),
    ] {
        let why = link(contract, function).expect_err("the contract does not have it");
        assert!(why.contains(&format!("`{function}`")), "{why}");
    }
}

#[test]
fn a_write_function_is_refused_under_the_read_contract() {
    let handles = SharedHandles::new();
    let world = Value::Handle(handles.ensure_world("orewyn:world"));
    let worlds = worlds(&handles);
    let caller = Caller {
        changes_blocks: false,
        call: 0,
        plugin: "test:reader".to_owned(),
        components: std::collections::BTreeMap::default(),
    };
    let text = |s: &str| Value::Str(s.to_owned());
    for (contract, function, args) in [
        (
            "host:entities/read",
            "remove",
            vec![world.clone(), Value::U32(1)],
        ),
        (
            "host:settings/read",
            "add",
            vec![text("config.toml"), text("key"), text("1"), text("")],
        ),
        (
            "host:data/read",
            "set-world",
            vec![world.clone(), text("test:key"), Value::Bytes(Vec::new())],
        ),
        ("host:placeholders/read", "clear", vec![world, text("name")]),
    ] {
        let answer = host_api::call(&worlds, &caller, contract, function, &args);
        assert!(
            matches!(answer, Err(ContractError::BadCall(_))),
            "{contract}.{function}: {answer:?}"
        );
    }
}
