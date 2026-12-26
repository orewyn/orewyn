use super::*;

fn of(pairs: &[(&str, &str)]) -> Versions {
    let mut out = Versions::new();
    for (name, version) in pairs {
        out.entry((*name).to_owned())
            .or_default()
            .insert((*version).to_owned());
    }
    out
}

#[test]
fn only_another_version_of_a_shared_package_drifts() {
    let workspace = of(&[("tokio", "1.0.0"), ("rand", "0.8.0"), ("rand", "0.9.0")]);
    let other = of(&[("tokio", "1.1.0"), ("rand", "0.8.0"), ("serde", "1.0.0")]);
    assert_eq!(drift(&workspace, &other), ["tokio 1.1.0"]);
}

#[test]
fn a_lock_file_that_git_ignores_or_that_is_missing_is_a_problem() -> Result<()> {
    let root = std::env::temp_dir().join(format!("orewyn-locks-{}", std::process::id()));
    for plugin in [
        "test/plugins/ignored",
        "test/plugins/missing",
        "test/plugins/kept",
        "skills",
        "test/fuzz",
    ] {
        fs::create_dir_all(root.join(plugin))?;
    }
    for plugin in [
        "test/plugins/ignored",
        "test/plugins/missing",
        "test/plugins/kept",
    ] {
        fs::write(root.join(plugin).join("Cargo.toml"), "[workspace]\n")?;
    }
    for lock in ["", "test/plugins/ignored", "test/plugins/kept"] {
        fs::write(root.join(lock).join("Cargo.lock"), "version = 4\n")?;
    }
    fs::write(
        root.join(".gitignore"),
        "/test/plugins/ignored/Cargo.lock\n",
    )?;
    ensure!(git(&root).args(["init", "--quiet"]).status()?.success());
    let mut problems = Vec::new();
    check(&root, &mut problems)?;
    fs::remove_dir_all(&root)?;
    let expected = [
        "test/plugins/ignored/Cargo.lock is ignored by git; remove the ignore rule and commit it",
        "test/plugins/missing/Cargo.lock is missing; run `cargo xtask sync-locks` and commit it",
    ];
    ensure!(problems == expected, "{problems:?}");
    Ok(())
}
