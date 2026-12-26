use proptest::prelude::*;

use super::*;
use crate::storage::anvil::Compression;
use crate::wire::{Nbt, NbtCompound};

fn nbt_bytes(fill: usize, seed: i32) -> Vec<u8> {
    let c = NbtCompound::new().with("DataVersion", Nbt::Int(seed)).with(
        "Blob",
        Nbt::ByteArray(vec![i8::try_from(seed % 100).unwrap(); fill]),
    );
    let mut out = Vec::new();
    c.encode_named("", &mut out);
    out
}

fn region_path(dir: &tempfile::TempDir) -> PathBuf {
    dir.path().join("r.-1.2.mca")
}

#[test]
fn a_new_file_is_empty_and_has_a_header() {
    let dir = tempfile::tempdir().unwrap();
    let mut file = RegionFile::open_or_create(&region_path(&dir)).unwrap();
    assert_eq!(file.region(), (-1, 2));
    assert!(file.chunks().is_empty());
    assert_eq!(file.read_chunk(3, 4).unwrap(), None);
    assert_eq!(std::fs::metadata(region_path(&dir)).unwrap().len(), 8192);
}

#[test]
fn every_compression_round_trips_through_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let mut file = RegionFile::open_or_create(&region_path(&dir)).unwrap();
    for (n, c) in [
        Compression::Gzip,
        Compression::Zlib,
        Compression::None,
        Compression::Lz4,
    ]
    .into_iter()
    .enumerate()
    {
        let (x, nbt) = (i32::try_from(n).unwrap(), nbt_bytes(5000, 7));
        file.write_chunk(x, 0, &nbt, c, 1_700_000_000).unwrap();
        assert_eq!(file.read_chunk(x, 0).unwrap().unwrap(), nbt);
    }
    let mut again = RegionFile::open(&region_path(&dir)).unwrap();
    assert_eq!(again.chunks().len(), 4);
    assert_eq!(again.timestamp(0, 0), Some(1_700_000_000));
    assert!(again.read_nbt(2, 0).unwrap().is_some());
}

#[test]
fn a_batch_of_writes_stores_every_chunk_and_the_last_of_a_repeat() {
    let dir = tempfile::tempdir().unwrap();
    let path = region_path(&dir);
    let (first, second, other) = (nbt_bytes(9000, 1), nbt_bytes(20, 2), nbt_bytes(5000, 3));
    let mut file = RegionFile::open_or_create(&path).unwrap();
    file.write_chunk(0, 0, &first, Compression::Zlib, 1)
        .unwrap();

    file.write_chunks(
        &[(0, 0, &first), (1, 0, &other), (0, 0, &second)],
        Compression::Zlib,
        2,
    )
    .unwrap();

    let mut file = RegionFile::open(&path).unwrap();
    assert_eq!(file.read_chunk(0, 0).unwrap(), Some(second));
    assert_eq!(file.read_chunk(1, 0).unwrap(), Some(other));
    assert_eq!(file.timestamp(0, 0), Some(2));
}

#[test]
fn a_large_chunk_goes_to_an_mcc_file_and_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut file = RegionFile::open_or_create(&region_path(&dir)).unwrap();
    let mut x = 99u32;
    let big: Vec<u8> = (0..2 << 20)
        .map(|_| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            x.to_le_bytes()[2]
        })
        .collect();
    file.write_chunk(1, 1, &big, Compression::None, 5).unwrap();
    let mcc = dir.path().join("c.-31.65.mcc");
    assert!(mcc.exists());
    assert_eq!(file.read_chunk(1, 1).unwrap().unwrap(), big);
    // Replacing it with a small chunk removes the external file.
    file.write_chunk(1, 1, &nbt_bytes(10, 1), Compression::Zlib, 6)
        .unwrap();
    assert!(!mcc.exists());
    file.delete_chunk(1, 1).unwrap();
    assert_eq!(file.read_chunk(1, 1).unwrap(), None);
}

#[test]
fn an_external_file_over_the_size_limit_is_refused_unread() {
    let dir = tempfile::tempdir().unwrap();
    let mut file = RegionFile::open_or_create(&region_path(&dir)).unwrap();
    let big = vec![7u8; 2 << 20];
    file.write_chunk(1, 1, &big, Compression::None, 5).unwrap();
    // A sparse file: it claims more than a chunk may hold and takes no disk.
    let mcc = OpenOptions::new()
        .write(true)
        .open(dir.path().join("c.-31.65.mcc"))
        .unwrap();
    mcc.set_len(crate::storage::anvil::compression::MAX_DECOMPRESSED as u64 + 1)
        .unwrap();
    let err = file.read_chunk(1, 1).unwrap_err().to_string();
    assert!(err.contains("over the limit"), "{err}");
}

#[test]
fn a_header_entry_outside_the_file_is_an_error_for_that_chunk_only() {
    let dir = tempfile::tempdir().unwrap();
    let path = region_path(&dir);
    let mut file = RegionFile::open_or_create(&path).unwrap();
    file.write_chunk(0, 0, &nbt_bytes(10, 1), Compression::Zlib, 1)
        .unwrap();
    drop(file);
    let mut bytes = std::fs::read(&path).unwrap();
    // Chunk (1, 0) points at sector 900.
    bytes[4..8].copy_from_slice(&(900u32 << 8 | 1).to_be_bytes());
    std::fs::write(&path, bytes).unwrap();
    let mut file = RegionFile::open(&path).unwrap();
    assert!(matches!(
        file.read_chunk(1, 0),
        Err(AnvilError::Corrupt { .. })
    ));
    assert!(file.read_chunk(0, 0).unwrap().is_some());
}

#[test]
fn an_unknown_compression_names_the_chunk() {
    let dir = tempfile::tempdir().unwrap();
    let path = region_path(&dir);
    let mut file = RegionFile::open_or_create(&path).unwrap();
    file.write_chunk(0, 0, &nbt_bytes(10, 1), Compression::None, 1)
        .unwrap();
    drop(file);
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[8192 + 4] = 127;
    std::fs::write(&path, bytes).unwrap();
    let err = RegionFile::open(&path)
        .unwrap()
        .read_chunk(0, 0)
        .unwrap_err();
    assert!(
        matches!(err, AnvilError::UnsupportedCompression { id: 127, .. }),
        "{err}"
    );
    assert!(err.to_string().contains("chunk (-32, 64)"), "{err}");
}

#[test]
fn a_file_name_that_is_not_a_region_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    assert!(RegionFile::open_or_create(&dir.path().join("region.mca")).is_err());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// After any sequence of writes and deletes, every stored chunk reads back,
    /// the file reopens to the same chunks, and no two chunks share a sector.
    #[test]
    fn writes_and_deletes_keep_every_chunk_readable(
        ops in proptest::collection::vec((0i32..4, 0i32..4, 0usize..9000, any::<bool>()), 1..40)
    ) {
        let dir = tempfile::tempdir().unwrap();
        let path = region_path(&dir);
        let mut file = RegionFile::open_or_create(&path).unwrap();
        let mut model: std::collections::BTreeMap<(i32, i32), Vec<u8>> = std::collections::BTreeMap::default();
        for (i, (x, z, size, delete)) in ops.into_iter().enumerate() {
            if delete {
                file.delete_chunk(x, z).unwrap();
                model.remove(&(x, z));
            } else {
                let nbt = nbt_bytes(size, i32::try_from(i).unwrap());
                file.write_chunk(x, z, &nbt, Compression::None, 1).unwrap();
                model.insert((x, z), nbt);
            }
        }
        let mut reopened = RegionFile::open(&path).unwrap();
        prop_assert_eq!(reopened.chunks().len(), model.len());
        let mut spans = Vec::new();
        for ((x, z), nbt) in &model {
            prop_assert_eq!(&reopened.read_chunk(*x, *z).unwrap().unwrap(), nbt);
            spans.push(reopened.valid_entry(index(*x, *z).unwrap()).unwrap());
        }
        spans.sort_unstable();
        for pair in spans.windows(2) {
            prop_assert!(pair[0].0 + pair[0].1 <= pair[1].0);
        }
    }
}

proptest! {
    #[test]
    fn any_file_is_a_region_or_an_error(
        first in 0u32..6,
        count in 0u8..6,
        bytes in proptest::collection::vec(any::<u8>(), 0..5000),
    ) {
        // A header whose first chunk points at the random bytes.
        let mut built = vec![0; 8192];
        let location = (first << 8 | u32::from(count)).to_be_bytes();
        built.splice(0..4, location);
        built.extend_from_slice(&bytes);
        let dir = tempfile::tempdir().unwrap();
        for input in [&bytes, &built] {
            std::fs::write(region_path(&dir), input).unwrap();
            if let Ok(mut file) = RegionFile::open(&region_path(&dir)) {
                for (x, z) in file.chunks() {
                    let _ = file.read_nbt(x, z);
                }
            }
        }
    }
}
