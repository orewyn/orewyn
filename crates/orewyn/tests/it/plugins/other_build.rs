//! A package of another build can name a contract that the instance runs too, as a contract
//! keeps its version while it changes. The log says which build to use, not that the version
//! does not run.

use crate::common::plugins;

/// A component whose entry point has the name of the host's and none of its functions.
const OTHER_BUILD: &str = r#"(component
  (instance $entry)
  (export "orewyn:plugin/entry@0.6.0" (instance $entry)))"#;

#[tokio::test]
async fn a_package_of_another_build_is_told_what_to_build_it_with() {
    let dir = plugins::stage(&[]);
    let manifest = "id = \"test:old\"\nversion = \"1.0.0\"\n";
    let wasm = wat::parse_str(OTHER_BUILD).unwrap();
    let bytes = orewyn::plugin::wasm_with_manifests(&wasm, manifest);
    std::fs::write(dir.path.join("old.wasm"), bytes).unwrap();

    let instance = plugins::start(&dir, "").await;
    let disabled = instance.load_report().disabled.clone();
    instance.shutdown().await;

    let [(plugin, why)] = disabled.as_slice() else {
        panic!("one plugin should be off: {disabled:?}");
    };
    assert_eq!(plugin, "test:old");
    let build = format!(
        "built with another build of Orewyn than this one; build it with Orewyn {} (commit {})",
        env!("CARGO_PKG_VERSION"),
        env!("OREWYN_COMMIT"),
    );
    assert!(why.contains(&build), "{why}");
    assert!(!why.contains("does not run"), "{why}");
}
