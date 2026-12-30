//! The prepared data file: a start writes it, the next one takes it, and a data folder
//! that cannot keep it still runs an instance.

use std::os::unix::fs::{MetadataExt as _, symlink};
use std::path::Path;

use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::tools::testclient::{LoginOutcome, TestClient};
use orewyn::version::VERSION_NAME;

use crate::common;

/// Links each entry of `from` into the new folder `to`, but not those in `left_out`.
fn link(from: &Path, to: &Path, left_out: &[&str]) {
    std::fs::create_dir(to).unwrap();
    for entry in std::fs::read_dir(from).expect("run `cargo xtask extract-data`") {
        let name = entry.unwrap().file_name();
        if !left_out.iter().any(|left| name == *left) {
            symlink(from.join(&name), to.join(&name)).unwrap();
        }
    }
}

/// A data folder of its own with the extracted data, and no prepared file.
fn data() -> tempfile::TempDir {
    let shared = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/vanilla")
        .join(VERSION_NAME);
    let dir = tempfile::tempdir().unwrap();
    let version = dir.path().join(VERSION_NAME);
    link(&shared, &version, &["prepared.bin", "reports"]);
    link(&shared.join("reports"), &version.join("reports"), &[]);
    dir
}

/// Starts an instance on `data`, joins it and stops it.
async fn visit(data: &Path) {
    let data = data.to_str().expect("a temporary path is text");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
         user-cache-file = {:?}\n[worlds.\"orewyn:world\"]\n",
        common::user_cache()
    );
    let config = common::clock::fast(Config::from_toml(&text).unwrap());
    let instance = Instance::start(&config).await.expect("instance starts");
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = client.login("Steve", |_, _| {}).await.unwrap();
    assert!(matches!(outcome, LoginOutcome::Finished(_)), "{outcome:?}");
    let seen = client.configure(None).await.unwrap();
    assert_eq!(seen.disconnected, None);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_second_start_takes_the_file_that_the_first_wrote() {
    let data = data();
    visit(data.path()).await;
    let file = data.path().join(VERSION_NAME).join("prepared.bin");
    // A file that is made again is a new one, renamed over the old.
    let written = std::fs::metadata(&file)
        .expect("the first start writes it")
        .ino();
    visit(data.path()).await;
    assert_eq!(std::fs::metadata(&file).unwrap().ino(), written);
}

#[tokio::test]
async fn an_instance_runs_when_the_file_cannot_be_written() {
    let data = data();
    // A folder in its place, which also stops the root user.
    let held = data.path().join(VERSION_NAME).join("prepared.bin/held");
    std::fs::create_dir_all(held).unwrap();
    visit(data.path()).await;
}
