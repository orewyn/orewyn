use std::collections::BTreeMap;

use proptest::prelude::*;

use super::*;

fn path(dir: &tempfile::TempDir) -> PathBuf {
    dir.path().join("r.-1.2.linear")
}

fn write(file: &mut LinearRegion, chunks: &[(i32, i32, &[u8])], timestamp: u32) {
    file.write_chunks(chunks, Compression::Zlib, timestamp)
        .unwrap();
}

#[test]
fn a_new_region_is_on_disk_with_its_first_chunk() {
    let dir = tempfile::tempdir().unwrap();
    let mut file = LinearRegion::open(&path(&dir), true).unwrap();
    assert!(file.chunks().unwrap().is_empty());
    assert_eq!(file.read_chunk(3, 4).unwrap(), None);
    assert!(!path(&dir).exists());
    write(&mut file, &[(3, 4, b"abc"), (31, 31, b"d")], 5);

    let mut again = LinearRegion::open(&path(&dir), false).unwrap();
    assert_eq!(again.chunks().unwrap(), [(3, 4), (31, 31)]);
    assert_eq!(again.read_chunk(3, 4).unwrap().unwrap(), b"abc");
    assert_eq!(again.read_chunk(31, 31).unwrap().unwrap(), b"d");
    again.delete_chunk(3, 4).unwrap();
    again.delete_chunk(9, 9).unwrap();
    let mut last = LinearRegion::open(&path(&dir), false).unwrap();
    assert_eq!(last.chunks().unwrap(), [(31, 31)]);
    assert_eq!(last.read_chunk(3, 4).unwrap(), None);
}

#[test]
fn a_failed_write_keeps_the_old_chunks() {
    let dir = tempfile::tempdir().unwrap();
    let mut file = LinearRegion::open(&path(&dir), true).unwrap();
    write(&mut file, &[(0, 0, b"old")], 1);
    // A folder where the temporary file must go makes the write fail.
    std::fs::create_dir(dir.path().join("r.-1.2.linear.tmp")).unwrap();
    assert!(
        file.write_chunks(&[(0, 0, b"new")], Compression::Zlib, 2)
            .is_err()
    );
    assert_eq!(file.read_chunk(0, 0).unwrap().unwrap(), b"old");
}

#[test]
fn a_damaged_file_is_refused_and_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let mut file = LinearRegion::open(&path(&dir), true).unwrap();
    write(&mut file, &[(0, 0, &[7; 4000])], 1);
    let good = std::fs::read(path(&dir)).unwrap();
    let mut flipped = good.clone();
    // The last byte of the last bucket, before the 8 bytes of the footer.
    let at = flipped.len() - 9;
    flipped[at] ^= 1;
    for (bytes, what) in [
        (flipped, "hash"),
        (good[..good.len() - 1].to_vec(), "whole Linear file"),
        (b"not linear".to_vec(), "whole Linear file"),
    ] {
        std::fs::write(path(&dir), &bytes).unwrap();
        let err = LinearRegion::open(&path(&dir), true).unwrap_err();
        assert!(err.to_string().contains(what), "{err}");
        assert_eq!(std::fs::read(path(&dir)).unwrap(), bytes);
    }
}

#[test]
fn another_file_name_or_position_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    assert!(LinearRegion::open(&dir.path().join("r.0.0.mca"), true).is_err());
    let mut file = LinearRegion::open(&path(&dir), true).unwrap();
    assert!(file.read_chunk(32, 0).is_err());
    assert!(file.delete_chunk(0, -1).is_err());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// After any writes and deletes the file holds exactly the chunks of a map.
    #[test]
    fn writes_and_deletes_match_a_map(
        ops in proptest::collection::vec((0i32..32, 0i32..32, 0usize..3000, any::<bool>()), 1..30)
    ) {
        let dir = tempfile::tempdir().unwrap();
        let mut file = LinearRegion::open(&path(&dir), true).unwrap();
        let mut model = BTreeMap::new();
        for (i, (x, z, size, delete)) in ops.into_iter().enumerate() {
            if delete {
                file.delete_chunk(x, z).unwrap();
                model.remove(&(z, x));
            } else {
                let nbt = vec![u8::try_from(i).unwrap(); size + 1];
                write(&mut file, &[(x, z, &nbt)], 1);
                model.insert((z, x), nbt);
            }
        }
        let mut again = LinearRegion::open(&path(&dir), true).unwrap();
        let stored = again.chunks().unwrap();
        prop_assert_eq!(&stored, &model.keys().map(|(z, x)| (*x, *z)).collect::<Vec<_>>());
        for ((z, x), nbt) in model {
            prop_assert_eq!(again.read_chunk(x, z).unwrap(), Some(nbt));
        }
    }
}
