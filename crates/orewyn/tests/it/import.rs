//! `orewyn import`: the config of a vanilla server folder starts an instance.

mod server_properties;

use crate::common::clock::count_ticks;
use std::path::Path;
use std::process::Command;

use orewyn::config::Config;
use orewyn::instance::Instance;

const FRESH: &str =
    include_str!("../../../orewyn-config/tests/fixtures/vanilla-server/server.properties");
const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");

fn import(server: &Path, config: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_orewyn"))
        .arg("import")
        .arg(server)
        .arg("--config")
        .arg(config)
        .output()
        .unwrap()
}

fn files(dir: &Path) -> Vec<(std::ffi::OsString, Vec<u8>)> {
    let mut all: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap())
        .map(|e| (e.file_name(), std::fs::read(e.path()).unwrap()))
        .collect();
    all.sort();
    all
}

#[tokio::test]
async fn the_config_of_a_vanilla_folder_starts_and_the_folder_stays() {
    let temp = tempfile::tempdir().unwrap();
    let server = temp.path().join("vanilla");
    std::fs::create_dir(&server).unwrap();
    let properties = FRESH
        .replace("server-port=25565", "server-port=0")
        .replace("server-ip=", "server-ip=127.0.0.1");
    std::fs::write(server.join("server.properties"), properties).unwrap();
    for list in [
        "ops.json",
        "whitelist.json",
        "banned-players.json",
        "banned-ips.json",
    ] {
        std::fs::write(server.join(list), "[]").unwrap();
    }
    let before = files(&server);
    let target = temp.path().join("orewyn/orewyn.toml");

    let out = import(&server, &target);

    assert!(out.status.success(), "{out:?}");
    let report = String::from_utf8(out.stdout).unwrap();
    assert!(!report.contains("enforce-secure-profile"), "{report}");
    assert_eq!(files(&server), before);
    assert!(target.with_file_name("whitelist.json").is_file());
    // A second run overwrites nothing.
    assert!(!import(&server, &target).status.success());
    // The world is made where a copy of the config points, so the folder of
    // the fixture gains it only when the instance runs.
    let text = std::fs::read_to_string(&target).unwrap();
    // The written config names the plugin that makes new chunks, which is not installed here.
    assert!(text.contains("fallow:world-gen"), "{text}");
    assert!(text.contains("chat-signing = \"require\""), "{text}");
    assert!(text.contains("mobs = \"fallow:mobs\""), "{text}");
    let text = text
        .replace("fallow:world-gen", "orewyn:flat")
        .replace("mobs = \"fallow:mobs\"\n", "");
    let mut config = Config::from_toml(&format!("data-dir = {DATA:?}\n{text}")).unwrap();
    config.plugins.dir = temp.path().join("plugins");
    let instance = Instance::start(&config)
        .await
        .inspect(count_ticks)
        .expect("instance starts");
    instance.shutdown().await;
}

#[test]
fn eula_txt_is_copied_as_it_is_when_the_server_has_one() {
    for eula in [Some("#a comment\r\neula=false\r\n"), None] {
        let temp = tempfile::tempdir().unwrap();
        let server = temp.path().join("vanilla");
        std::fs::create_dir(&server).unwrap();
        std::fs::write(server.join("server.properties"), FRESH).unwrap();
        if let Some(eula) = eula {
            std::fs::write(server.join("eula.txt"), eula).unwrap();
        }
        let target = temp.path().join("orewyn/orewyn.toml");

        let out = import(&server, &target);

        assert!(out.status.success(), "{out:?}");
        let copy = std::fs::read_to_string(target.with_file_name("eula.txt")).ok();
        assert_eq!(copy.as_deref(), eula);
    }
}
