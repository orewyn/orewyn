use super::*;

/// A data folder with one file of `size` bytes, and a secret beside it.
fn data(size: usize) -> (tempfile::TempDir, Arc<VanillaFiles>) {
    let dir = tempfile::tempdir().unwrap();
    let version = dir.path().join(crate::version::VERSION_NAME);
    std::fs::create_dir_all(version.join("data/minecraft")).unwrap();
    std::fs::write(version.join("version.json"), "{}").unwrap();
    crate::extraction::record(&version).unwrap();
    std::fs::write(version.join("data/minecraft/big.bin"), vec![7; size]).unwrap();
    std::fs::write(dir.path().join("secret"), "secret").unwrap();
    let files = VanillaFiles::new(dir.path());
    (dir, files)
}

#[test]
fn folders_and_files_are_read_in_parts() {
    let (_dir, files) = data(1_500_000);
    assert_eq!(files.list("data").unwrap(), "minecraft/");
    let path = "data/minecraft/big.bin";
    assert_eq!(files.file(path).unwrap().1, 1_500_000);
    assert_eq!(files.read(path, 0).unwrap().len(), 1 << 20);
    assert_eq!(
        files.read(path, 1 << 20).unwrap().len(),
        1_500_000 - (1 << 20)
    );
    assert!(files.read(path, 1_500_000).unwrap().is_empty());
    assert!(files.read(path, u64::MAX).unwrap().is_empty());
    assert!(files.read("data", 0).is_err());
}

#[test]
fn no_path_leaves_the_folder() {
    let (dir, files) = data(1);
    let secret = dir.path().join("secret");
    #[cfg(unix)]
    std::os::unix::fs::symlink(
        &secret,
        dir.path().join(crate::version::VERSION_NAME).join("link"),
    )
    .unwrap();
    let absolute = secret.to_string_lossy().into_owned();
    for path in [
        "../secret",
        "data/../../secret",
        "./version.json",
        &absolute,
    ] {
        let why = files.read(path, 0).unwrap_err();
        assert!(why.contains("not a path inside"), "{path}: {why}");
    }
    #[cfg(unix)]
    assert!(
        files
            .read("link", 0)
            .unwrap_err()
            .contains("not a path inside")
    );
}

#[test]
fn data_of_another_extraction_is_refused() {
    let (dir, files) = data(1);
    let version = dir.path().join(crate::version::VERSION_NAME);
    std::fs::write(version.join("extraction.sha256"), "old").unwrap();
    let why = files.read("version.json", 0).unwrap_err();
    assert!(why.contains("another version"), "{why}");
    let none = VanillaFiles::default().list("").unwrap_err();
    assert_eq!(none, "this instance has no vanilla data");
}

#[test]
fn the_block_registry_is_that_of_the_report_or_of_the_instance() {
    let (dir, files) = data(1);
    let reports = dir
        .path()
        .join(crate::version::VERSION_NAME)
        .join("reports");
    std::fs::create_dir_all(&reports).unwrap();
    let report = r#"{"minecraft:air":{"states":[{"id":0,"default":true}]},
        "minecraft:lever":{"states":[{"id":1,"default":true,"properties":{"powered":"false"}},
        {"id":2,"properties":{"powered":"true"}}]}}"#;
    std::fs::write(reports.join("blocks.json"), report).unwrap();
    let from_report = BlockRegistry::from_report(report).unwrap();
    let answered = BlockRegistry::from_packed(&files.blocks().unwrap()).unwrap();
    assert_eq!(answered, from_report);

    // The registry that the instance holds is answered without the report.
    let held = VanillaFiles::default();
    held.set_blocks(&Arc::new(from_report.clone()));
    let answered = BlockRegistry::from_packed(&held.blocks().unwrap()).unwrap();
    assert_eq!(answered, from_report);
}
