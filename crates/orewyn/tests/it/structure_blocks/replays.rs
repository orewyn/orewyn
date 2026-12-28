//! A replay of a session that saved a structure writes no file, and still reads what was
//! saved.

use orewyn::instance::replay::run;
use orewyn::kernel::replay::read;
use orewyn::storage::anvil::write_structure;
use orewyn::tools::testclient::protocol::generated::types::{StructureMode, StructureUpdateType};

use super::{file, pair, press, said, screen};
use crate::common::building::{joined, place, world};
use crate::common::lists::Lists;
use crate::common::plugins;
use crate::common::replays::copy;
use crate::common::worlds::seen;

#[tokio::test]
async fn a_replayed_save_writes_no_file() {
    let dir = plugins::package_of("orewyn_test_flat");
    let temp = std::env::temp_dir();
    let folder = temp.join(format!(
        "orewyn-structure-replay-world-{}",
        std::process::id()
    ));
    let recording = temp.join(format!(
        "orewyn-structure-replay-{}.orewynrpl",
        std::process::id()
    ));
    let pristine = folder.with_extension("pristine");
    let _ = std::fs::remove_dir_all(&folder);
    let _ = std::fs::remove_dir_all(&pristine);
    std::fs::create_dir_all(file(&folder, "pair").parent().unwrap()).unwrap();
    write_structure(&file(&folder, "pair"), &pair(), 1).unwrap();
    let lists = Lists::new("structure-replay");
    let rest = lists.toml() + &world("creative", 0.5, Some(&folder));
    // A first run makes the folder a world, which the session and the replay start from.
    plugins::start(&dir, &rest).await.shutdown().await;
    copy(&folder, &pristine).unwrap();
    // The keys of the lists are outside every table, so they stay first.
    let extra = format!(
        "{}[replay]\nrecord = true\npath = {:?}\nfull-outputs = true\n{}",
        lists.toml(),
        recording.display().to_string(),
        world("creative", 0.5, Some(&folder))
    );
    let instance = plugins::start(&dir, &extra).await;
    let mut ann = joined(&instance, "Ann").await;
    place(&mut ann, "structure_block", [1, 62, 2], 1).await;
    seen(&mut ann, 600).await;
    let save = screen(StructureMode::Save, "acme:box", [3, 1, 1]);
    let got = press(&mut ann, StructureUpdateType::SaveArea, &save).await;
    assert_eq!(got, said("save_success", "acme:box"));
    let load = screen(StructureMode::Load, "acme:box", [3, 1, 1]);
    let got = press(&mut ann, StructureUpdateType::LoadArea, &load).await;
    assert_eq!(got, said("load_success", "acme:box"));
    drop(ann);
    instance.shutdown().await;
    let recorded = read(&std::fs::read(&recording).unwrap()).unwrap();
    let _ = std::fs::remove_file(&recording);

    std::fs::remove_dir_all(&folder).unwrap();
    copy(&pristine, &folder).unwrap();
    let config = plugins::config(&dir, &extra);
    let outcome = run(&config, &recorded, Vec::new(), true).unwrap();
    assert!(!file(&folder, "box").exists(), "the replay wrote the file");
    assert_eq!(outcome.divergence, None);
    let _ = std::fs::remove_dir_all(&folder);
    let _ = std::fs::remove_dir_all(&pristine);
}
