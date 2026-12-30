//! `orewyn certs` makes certificates that the link accepts.

use std::process::Command;

use orewyn::net::link::{Identity, Role};

fn certs(args: &[&str]) -> bool {
    Command::new(env!("CARGO_BIN_EXE_orewyn"))
        .arg("certs")
        .args(args)
        .output()
        .unwrap()
        .status
        .success()
}

#[test]
fn the_certs_command_makes_a_ca_and_instances() {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path().join("cluster");
    let at = at.to_str().unwrap();
    for bad in [
        ["--game", "a", "--proxy", "a"],
        ["--game", "a", "--game", "ca"],
        ["--game", "a", "--days", "0"],
    ] {
        assert!(!certs(&[[at].as_slice(), &bad].concat()), "{bad:?}");
        assert!(!dir.path().join("cluster").exists(), "nothing written");
    }
    assert!(certs(&[at, "--proxy", "proxy-1", "--game", "game-1"]));
    // A later run adds an instance under the same CA.
    assert!(certs(&[at, "--game", "game-2", "--days", "30"]));
    for (name, role) in [
        ("proxy-1", Role::Proxy),
        ("game-1", Role::Game),
        ("game-2", Role::Game),
    ] {
        let identity = Identity::load(at.as_ref(), &name.parse().unwrap()).unwrap();
        assert_eq!(identity.role(), role);
    }
    assert!(!certs(&[at, "--game", "game-1"]), "never overwritten");
    assert!(!certs(&[at, "--game", "Game_3"]), "bad name");
    assert!(!certs(&["--game", "game-3"]), "no folder");
}

#[test]
fn the_certs_command_revokes_one_instance() {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path().to_str().unwrap();
    assert!(!certs(&[at, "--revoke", "game-1"]), "no CA");
    assert!(
        !dir.path().join("ca.pem").exists(),
        "a revocation makes no CA"
    );
    assert!(certs(&[at, "--game", "game-1"]));
    assert!(!certs(&[at, "--revoke", "game-2"]), "no such instance");
    assert!(certs(&[at, "--revoke", "game-1"]));
    assert!(dir.path().join("crl.pem").exists());
    assert!(!dir.path().join("game-1.key").exists(), "set aside");
    // A new certificate for the name, also in the run that revokes.
    assert!(certs(&[at, "--game", "game-1"]));
    assert!(certs(&[at, "--revoke", "game-1", "--game", "game-1"]));
    Identity::load(dir.path(), &"game-1".parse().unwrap()).unwrap();
}
