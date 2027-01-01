//! `orewyn extract-data` asks for the Minecraft EULA before it downloads anything.

use std::process::{Command, Stdio};

#[test]
fn nothing_is_fetched_without_the_eula() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("eula.txt"), "eula=false\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_orewyn"))
        .arg("extract-data")
        .current_dir(dir.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!out.status.success());
    let said = String::from_utf8_lossy(&out.stderr);
    for part in ["--accept-eula", "eula.txt", "https://aka.ms/MinecraftEULA"] {
        assert!(said.contains(part), "{said}");
    }
    let left: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left, ["eula.txt"]);
}
