use alloc::vec;

use super::*;

#[test]
fn a_forged_length_does_not_allocate() {
    let mut forged = vec![10, 0, 0, 7, 0, 1, b'x'];
    forged.extend(i32::MAX.to_be_bytes());
    assert!(matches!(read(&forged), Err(Error::Nbt(_))));
}

#[test]
fn deep_nesting_fails() {
    let mut deep = vec![10, 0, 0];
    for _ in 0..40 {
        deep.extend([10, 0, 1, b'a']);
    }
    assert!(matches!(read(&deep), Err(Error::Nbt(_))));
}

#[test]
fn a_gzip_file_reads_back() {
    let root = Tag::Compound(vec![("a".into(), Tag::Longs(vec![-1, 2]))]);
    let mut bytes = Vec::new();
    write(&root, &mut bytes);
    let file = gzip::deflate(&bytes);
    assert_eq!(read(&gzip::inflate(&file, bytes.len()).unwrap()), Ok(root));
    assert!(matches!(gzip::inflate(&file, 4), Err(Error::Gzip(_))));
}
