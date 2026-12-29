//! What the binary writes and logs when it starts beside a `server.properties`.

use std::path::{Path, PathBuf};
use std::process::Command;

use orewyn::config::Config;

use super::{PASSWORD, folder, load};

/// Runs the binary in `dir` as far as the plugin check, and returns its log.
fn check(dir: &Path) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_orewyn"))
        .arg("--check-plugins")
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .env_remove("RUST_LOG")
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap() + &String::from_utf8(out.stderr).unwrap()
}

#[test]
fn a_first_start_leaves_every_key_to_the_properties_and_changes_no_other_file() {
    let dir = tempfile::tempdir().unwrap();
    let files: [(PathBuf, &str); 2] = [
        (
            dir.path().join("server.properties"),
            "motd=Mine\nlevel-name=world\n",
        ),
        (dir.path().join("world/level.dat"), "a vanilla world"),
    ];
    std::fs::create_dir(dir.path().join("world")).unwrap();
    for (path, text) in &files {
        std::fs::write(path, text).unwrap();
    }

    let log = check(dir.path());

    let created = std::fs::read_to_string(dir.path().join("orewyn.toml")).unwrap();
    let set: Vec<_> = created
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with(['#', '[']))
        .collect();
    assert_eq!(set.len(), 1, "{set:?}");
    assert!(set[0].starts_with("config-version = "), "{set:?}");
    assert!(created.contains("\n# motd = "), "{created}");
    assert_eq!(Config::from_toml(&created).unwrap(), Config::default());
    assert_eq!(load(dir.path()).unwrap().motd, "Mine");
    assert!(log.contains("minecraft.config.key=motd"), "{log}");
    for (path, text) in &files {
        assert_eq!(&std::fs::read_to_string(path).unwrap(), text);
    }
    assert_eq!(
        std::fs::read_dir(dir.path().join("world")).unwrap().count(),
        1
    );
}

#[test]
fn the_log_names_each_property_and_never_a_secret() {
    let properties = format!(
        "motd=Hidden\nenable-rcon=true\nrcon.password={PASSWORD}\n\
         level-seed=4\nnot-a-property=1\nmax-players={PASSWORD}\nrcon.pasword {PASSWORD}\n"
    );
    let dir = folder("motd = \"Own\"\n", &properties);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let path = dir.path().join("server.properties");
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o644)).unwrap();
    }

    let log = check(dir.path());

    let line = |name: &str| {
        let key = format!("minecraft.config.key={name}");
        let found = log.lines().find(|l| l.split(' ').any(|word| word == key));
        found
            .unwrap_or_else(|| panic!("no line of {name}: {log}"))
            .to_owned()
    };
    assert!(line("motd").contains("hides"));
    assert!(line("rcon.password").contains("applied a property"));
    assert!(line("level-seed").contains("takes no world"));
    assert!(line("not-a-property").contains("does not know"));
    assert!(line("max-players").contains("not a number"));
    assert!(line("rcon.pasword").contains("does not know"));
    assert!(!log.contains(PASSWORD), "{log}");
    if cfg!(unix) {
        let warned =
            |l: &str| l.contains("readable by other users") && l.contains("server.properties");
        assert!(log.lines().any(warned), "{log}");
    }
}
