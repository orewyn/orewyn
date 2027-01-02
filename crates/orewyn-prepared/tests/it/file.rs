use std::io::{self, Cursor};
use std::path::Path;

use orewyn_prepared::{Identity, Refused, parse, read, write};
use proptest::prelude::*;

const OURS: Identity<'_> = Identity {
    version: "1.21.11",
    extraction: "extraction",
    code: "code",
};

fn written(path: &Path) -> io::Result<Vec<u8>> {
    write(path, &OURS, &[("a", b"first"), ("b", b"second")])?;
    std::fs::read(path)
}

#[test]
fn what_is_written_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("prepared.bin");
    written(&path).unwrap();
    let mut file = read(&path, &OURS).unwrap();
    assert_eq!(file.names().collect::<Vec<_>>(), ["a", "b"]);
    assert_eq!(file.section("b").unwrap(), Some(b"second".to_vec()));
    assert_eq!(file.section("c").unwrap(), None);
    // No temporary file stays.
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn a_foreign_file_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let bytes = written(&dir.path().join("prepared.bin")).unwrap();
    let other = |identity| parse(Cursor::new(&bytes), &identity).unwrap_err();
    let version = Identity {
        version: "1.0",
        ..OURS
    };
    let extraction = Identity {
        extraction: "other",
        ..OURS
    };
    let code = Identity {
        code: "other",
        ..OURS
    };
    assert!(matches!(other(version), Refused::Version));
    assert!(matches!(other(extraction), Refused::Extraction));
    assert!(matches!(other(code), Refused::Code));
    let refused = parse(Cursor::new(b"something else"), &OURS).unwrap_err();
    assert!(matches!(refused, Refused::Foreign));
}

#[test]
fn a_missing_cut_or_altered_file_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("prepared.bin");
    assert!(matches!(read(&path, &OURS), Err(Refused::Io(_))));
    let bytes = written(&path).unwrap();
    for length in 0..bytes.len() {
        assert!(parse(Cursor::new(&bytes[..length]), &OURS).is_err(), "{length}");
    }
    let mut longer = bytes.clone();
    longer.push(0);
    assert!(matches!(parse(Cursor::new(longer), &OURS), Err(Refused::Cut)));
    let mut altered = bytes;
    *altered.last_mut().unwrap() ^= 1;
    let mut file = parse(Cursor::new(altered), &OURS).unwrap();
    assert!(matches!(file.section("b"), Err(Refused::Altered)));
    assert!(file.section("a").is_ok());
}

#[test]
fn a_folder_that_cannot_be_written_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("missing/prepared.bin");
    assert!(write(&path, &OURS, &[]).is_err());
}

proptest! {
    #[test]
    fn any_bytes_never_panic(
        bytes in proptest::collection::vec(any::<u8>(), 0..512),
        at in any::<prop::sample::Index>(),
        bit in 0..8u8,
    ) {
        let _ = parse(Cursor::new(&bytes), &OURS);
        // A whole file with one bit changed, and with any bytes after its header.
        let dir = tempfile::tempdir().unwrap();
        let mut altered = written(&dir.path().join("prepared.bin")).unwrap();
        let at = at.index(altered.len());
        altered[at] ^= 1 << bit;
        let mut behind = altered[..at].to_vec();
        behind.extend_from_slice(&bytes);
        for file in [altered, behind] {
            if let Ok(mut file) = parse(Cursor::new(file), &OURS) {
                let names: Vec<String> = file.names().map(str::to_owned).collect();
                for name in names {
                    let _ = file.section(&name);
                }
            }
        }
    }
}
