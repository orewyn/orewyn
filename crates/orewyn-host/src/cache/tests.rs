use std::os::unix::fs::{PermissionsExt as _, symlink};

use super::*;

fn mode(path: &Path) -> io::Result<u32> {
    Ok(std::fs::metadata(path)?.permissions().mode() & 0o777)
}

#[test]
fn the_compiled_directory_is_for_its_owner_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let compiled = tmp.path().join(COMPILED);
    std::fs::create_dir(&compiled).unwrap();
    std::fs::set_permissions(&compiled, std::fs::Permissions::from_mode(0o777)).unwrap();
    private_dir(tmp.path(), &compiled).unwrap();
    assert_eq!(mode(&compiled).unwrap(), 0o700);
}

#[test]
fn a_directory_that_others_can_write_to_is_not_used() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::set_permissions(tmp.path(), std::fs::Permissions::from_mode(0o770)).unwrap();
    let refused = private_dir(tmp.path(), &tmp.path().join(COMPILED)).unwrap_err();
    assert_eq!(refused.kind(), io::ErrorKind::PermissionDenied);
    assert!(!tmp.path().join(COMPILED).exists());
}

#[test]
fn a_compiled_directory_that_is_a_link_is_not_used() {
    let tmp = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let compiled = tmp.path().join(COMPILED);
    symlink(elsewhere.path(), &compiled).unwrap();
    let refused = private_dir(tmp.path(), &compiled).unwrap_err();
    assert_eq!(refused.kind(), io::ErrorKind::PermissionDenied);
}
