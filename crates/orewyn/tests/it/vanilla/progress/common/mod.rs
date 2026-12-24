#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stderr,
    dead_code,
    reason = "test helpers, not all used by each test"
)]

use std::path::{Path, PathBuf};

use orewyn::vanilla::progress::{Catalogue, Id, Timestamp};

pub fn data() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1")
}

fn present() -> bool {
    let present = data().join("version.json").exists();
    if !present {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
    }
    present
}

pub fn vanilla() -> Option<Catalogue> {
    present().then(|| Catalogue::load(&data()).unwrap())
}

pub fn registries() -> Option<serde_json::Value> {
    present().then(|| {
        let text = std::fs::read(data().join("reports/registries.json")).unwrap();
        serde_json::from_slice(&text).unwrap()
    })
}

pub fn count_json(dir: &Path) -> usize {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .map(|p| {
            if p.is_dir() {
                count_json(&p)
            } else {
                usize::from(p.extension().is_some_and(|x| x == "json"))
            }
        })
        .sum()
}

pub fn id(text: &str) -> Id {
    Id::parse(text).unwrap()
}

pub fn at(seconds: i64) -> Timestamp {
    Timestamp::utc(1_700_000_000 + seconds)
}
