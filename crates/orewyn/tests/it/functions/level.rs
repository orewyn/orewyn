//! `function-permission-level`: the commands that a data pack function may hold, and the
//! level that it runs at.

use std::path::Path;

use crate::common;

use common::building::{joined, start, world};
use common::folders::pack_meta;
use common::lists::Lists;
use common::worlds::{message, until};
use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;

/// A pack whose tick function makes Ann an operator, which needs level 3, and whose
/// function `t:plain` needs level 2.
fn pack(folder: &Path) {
    pack_meta(folder, "tests");
    let root = folder.join("datapacks/tests/data");
    let write = |path: &str, text: &str| {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write("t/function/lift.mcfunction", "op Ann");
    write("t/function/plain.mcfunction", "say plain");
    write(
        "minecraft/tags/function/tick.json",
        "{\"values\":[\"t:lift\"]}",
    );
}

/// Ann, who starts as no operator, calls `t:plain` under `level` until she is told `wanted`.
async fn calls_until(level: u8, name: &str, wanted: &str) -> Instance {
    let folder = tempfile::tempdir().unwrap();
    pack(folder.path());
    let lists = Lists::new(name);
    lists.write("ops.json", "[]");
    let extra = format!("function-permission-level = {level}\n")
        + &lists.toml()
        + &world("creative", 0.5, Some(folder.path()));
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let call = async |c: &mut TestClient, time| {
        c.command("function t:plain").await?;
        c.seen_for(time).await
    };
    let wanted = message(wanted);
    let got = until(&mut ann, call, |got| got.contains(&wanted)).await;
    assert!(got.contains(&wanted), "{got:?}");
    instance
}

#[tokio::test]
async fn a_function_holds_and_runs_the_commands_of_the_configured_level() {
    // The tick function ran `op Ann`, so she may call a function.
    let instance = calls_until(3, "function-level-three", "[Ann] plain").await;
    instance.shutdown().await;

    // Level 2 leaves `op` out, so she stays no operator.
    let unknown = "Unknown or incomplete command: function";
    let instance = calls_until(2, "function-level-two", unknown).await;
    instance.shutdown().await;
}
