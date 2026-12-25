//! A plugin chooses the signature of its imports. One that does not answer with the
//! `result` of the contract is refused when it loads, so no host function writes a result
//! where there is none (CWE-248).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::logs;
use common::plugins::{self, Dir};
use common::reload;

use super::status::status;

/// The manifest of the hostile plugin.
const MANIFEST: &str = "id = \"test:hostile\"\nversion = \"1.0.0\"\nkind = \"extension\"\n\
     [permissions]\nrequest = [\"host:log/write\", \"host:instance/read\"]\n";

/// A component that imports `function` of `interface` with no result and calls it as it
/// is instantiated. `params` are its component parameters, and `flat` is what the core
/// function takes for them.
fn component(interface: &str, function: &str, params: &str, flat: usize) -> String {
    let takes = "(param i32)".repeat(flat);
    let zeros = "(i32.const 0)".repeat(flat);
    format!(
        r#"(component
  (import "{interface}" (instance $host (export "{function}" (func {params}))))
  (core module $memory (memory (export "mem") 1))
  (core instance $memory (instantiate $memory))
  (core func $call (canon lower (func $host "{function}") (memory (core memory $memory "mem"))))
  (core module $main
    (import "host" "call" (func $call {takes}))
    (func $start (call $call {zeros}))
    (start $start))
  (core instance (instantiate $main (with "host" (instance (export "call" (func $call)))))))"#
    )
}

fn package(wat: &str) -> Dir {
    let permissions = ["host:log/write", "host:instance/read"];
    let dir = plugins::stage(&[]).approve("test:hostile", &permissions);
    let bytes = orewyn::plugin::wasm_with_manifests(&wat::parse_str(wat).unwrap(), MANIFEST);
    std::fs::write(dir.path.join("hostile.wasm"), bytes).unwrap();
    dir
}

/// Why the instance left the plugin off, after it started and while it answers.
async fn refusal(wat: &str) -> String {
    let dir = package(wat);
    let instance = plugins::start(&dir, "").await;
    let disabled = instance.load_report().disabled.clone();
    let [(plugin, why)] = disabled.as_slice() else {
        panic!("one plugin should be off: {disabled:?}");
    };
    assert_eq!(plugin, "test:hostile");
    assert!(!status(&instance).await["description"].is_null());
    instance.shutdown().await;
    why.clone()
}

#[tokio::test]
async fn a_log_import_with_no_result_is_refused() {
    let params = r#"(param "level" u8) (param "message" string)"#;
    let why = refusal(&component("host:log/log@0.2.0", "write", params, 3)).await;
    assert!(why.contains("`write` of `host:log/log@0.2.0`"), "{why}");
}

#[tokio::test]
async fn an_instance_import_with_no_result_is_refused() {
    let interface = "host:instance/read@0.1.0";
    let why = refusal(&component(interface, "offline-mode", "", 0)).await;
    let import = "`offline-mode` of `host:instance/read@0.1.0`";
    assert!(why.contains(import), "{why}");
}

#[tokio::test]
async fn a_running_instance_keeps_running_when_such_a_plugin_is_added() {
    logs::capture();
    let params = r#"(param "level" u8) (param "message" string)"#;
    let dir = package(&component("host:log/log@0.2.0", "write", params, 3));
    let file = dir.path.join("hostile.wasm");
    let bytes = std::fs::read(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    let run = reload::start(dir, "").await;
    std::fs::write(&file, bytes).unwrap();
    run.wait_for_log(&["`write` of `host:log/log@0.2.0`"]).await;
    assert!(!run.motd().await.is_empty());
    run.shutdown().await;
}
