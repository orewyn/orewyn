//! `cargo orewyn build` puts the `data` folder into the package, and refuses what an
//! instance would refuse.

use std::fs;
use std::path::Path;
use std::process::Command;

use super::succeeds;

fn write_crate(dir: &Path) {
    let sdk = Path::new(env!("CARGO_MANIFEST_DIR")).join("../orewyn-sdk");
    let cargo = format!(
        "[package]\nname = \"with_files\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\
         [lib]\ncrate-type = [\"cdylib\"]\n[workspace]\n\
         [dependencies]\norewyn = {{ package = \"orewyn-sdk\", path = '{}', \
         default-features = false, features = [\"plugin\"] }}\n\
         [profile.release]\nopt-level = \"s\"\npanic = \"abort\"\nstrip = true\n",
        sdk.display()
    );
    let manifest = "[[plugin]]\nid = \"test:files\"\nversion = \"0.1.0\"\n\
                    [plugin.permissions]\nrequest = [\"host:registry/write\"]\n";
    let code = "#![no_std]\nuse orewyn::prelude::*;\n\
                #[orewyn::plugin(id = \"test:files\")]\n#[derive(Default)]\nstruct Files;\n\
                #[orewyn::handlers(id = \"test:files\")]\nimpl Files {}\n";
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::create_dir_all(dir.join("data/test/banner_pattern")).unwrap();
    fs::write(dir.join("Cargo.toml"), cargo).unwrap();
    fs::write(dir.join("orewyn.toml"), manifest).unwrap();
    fs::write(dir.join("src/lib.rs"), code).unwrap();
}

#[test]
fn the_data_folder_goes_into_the_package_and_a_wrong_file_fails_the_build() {
    let krate = Path::new(env!("CARGO_TARGET_TMPDIR")).join("with-files");
    write_crate(&krate);
    let file = krate.join("data/test/banner_pattern/a.json");
    let mut build = Command::new(env!("CARGO_BIN_EXE_cargo-orewyn"));
    build
        .current_dir(&krate)
        .args(["orewyn", "build", "--release"]);

    fs::write(&file, r#"{"asset_id": "test:a", "translation_key": "a"}"#).unwrap();
    succeeds(&mut build);
    let package = fs::read(krate.join("target/orewyn/with_files.wasm")).unwrap();
    let manifests = orewyn::plugin::manifests_from_wasm(&package).unwrap();
    assert!(
        manifests[0]
            .data
            .contains_key("data/test/banner_pattern/a.json")
    );

    fs::write(&file, "{}").unwrap();
    let out = build.output().unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{said}");
    assert!(said.contains("data/test/banner_pattern/a.json"), "{said}");
}
