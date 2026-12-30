use std::fs;

use super::*;
use crate::standards::sources::{self, source};

/// A repository whose `origin/main` holds the files.
struct Repo(tempfile::TempDir);

impl Repo {
    fn new(files: &[(&str, &str)]) -> Self {
        let repo = Self(tempfile::tempdir().expect("a folder"));
        repo.git("init -q -b main");
        for (path, text) in files {
            repo.write(path, text);
        }
        repo.commit();
        repo.git("update-ref refs/remotes/origin/main HEAD");
        repo
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.path().join(path);
        fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
        fs::write(path, text).expect("a file");
    }

    fn git(&self, args: &str) {
        let identity = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        let status = crate::standards::git(self.0.path())
            .args(identity)
            .args(args.split(' '))
            .status()
            .expect("git runs");
        assert!(status.success(), "git {args}");
    }

    fn commit(&self) {
        self.git("add -A");
        self.git("commit -q --no-verify -m change");
    }

    fn check(&self) -> Result<Vec<String>> {
        let mut problems = Vec::new();
        check(self.0.path(), &sources::read(self.0.path())?, &mut problems)?;
        Ok(problems)
    }

    fn problems(&self) -> Vec<String> {
        self.check().expect("the check runs")
    }
}

const ONE: &str = "unsafe fn f() {}";
const TWO: &str = "unsafe fn f() {} unsafe fn g() {}";

#[test]
fn only_code_counts_in_hand_written_files() {
    let code = "// unsafe, #[allow(a)]\nconst A: &str = \"unsafe map_err(|_|\";\n\
                unsafe fn f() { unsafe {} }\n\
                #![allow(a, reason = \"b\")]\n#[cfg_attr(test, allow(c))]\n#[expect(d)]\n\
                fn g() { x.map_err(|_| E); x.map_err(|e| E(e)); x.map_err(move |_e| E); allow(1); }";
    let files = [
        source("crates/a/src/lib.rs", code),
        source("test/fuzz/src/lib.rs", "fn f() { m!(y.map_err(|_| E)) }"),
        source("crates/a/src/generated/x.rs", "unsafe fn g() {}"),
    ];
    let found = counts(&files).expect("the files parse");
    let expected = [
        ("crates/a/src/lib.rs".to_owned(), [2, 2, 1, 0]),
        ("test/fuzz/src/lib.rs".to_owned(), [0, 0, 1, 0]),
    ];
    assert_eq!(found, Counts::from(expected));
}

#[test]
fn a_built_in_command_counts_in_tests_alone() {
    let lines = "const A: [&str; 3] = [\"give Ann stick\", \"version\", \"list of kits\"];\n\
                 fn t() { i.command(\"/time set day\"); i.command(&format!(\"list {x}\")); \
                 i.command(\"scene give Ann 1 stick\"); e.expect(\"test config\"); }";
    let files = [
        source("crates/a/tests/it/main.rs", lines),
        source("crates/a/src/lib.rs", lines),
    ];
    let found = counts(&files).expect("the files parse");
    let expected = [("crates/a/tests/it/main.rs".to_owned(), [0, 0, 0, 3])];
    assert_eq!(found, Counts::from(expected));
}

#[test]
fn a_total_may_fall_or_move_but_not_rise() {
    let repo = Repo::new(&[("crates/a/src/lib.rs", TWO)]);
    assert_eq!(repo.problems(), Vec::<String>::new());

    repo.write("crates/a/src/lib.rs", ONE);
    assert_eq!(repo.problems(), Vec::<String>::new());
    repo.write("crates/b/src/lib.rs", ONE);
    assert_eq!(repo.problems(), Vec::<String>::new());

    repo.write("crates/b/src/lib.rs", TWO);
    let rose = "ratchet unsafe: 3 uses, and 2 where the branch left main: remove the new ones. \
                Rose in crates/b/src/lib.rs (0 to 2)";
    assert_eq!(repo.problems(), [rose]);
    repo.commit();
    assert_eq!(repo.problems(), [rose]);
}

#[test]
fn two_branches_that_remove_uses_pass_alone_and_merged() {
    let repo = Repo::new(&[("a.rs", TWO), ("b.rs", TWO)]);
    for (branch, file) in [("first", "a.rs"), ("second", "b.rs")] {
        repo.git(&format!("checkout -q -b {branch} main"));
        repo.write(file, ONE);
        repo.commit();
        assert_eq!(repo.problems(), Vec::<String>::new());
    }
    repo.git("checkout -q main");
    repo.git("merge -q --no-edit first");
    repo.git("merge -q --no-edit second");
    assert_eq!(repo.problems(), Vec::<String>::new());
    repo.git("update-ref refs/remotes/origin/main HEAD");
    assert_eq!(repo.problems(), Vec::<String>::new());
}

#[test]
fn without_a_merge_base_the_ratchets_pass() {
    let repo = Repo::new(&[("a.rs", ONE)]);
    repo.git("update-ref -d refs/remotes/origin/main");
    repo.write("a.rs", TWO);
    assert_eq!(repo.problems(), Vec::<String>::new());
}

#[test]
fn a_file_that_git_cannot_read_is_an_error() {
    let repo = Repo::new(&[("a.rs", TWO)]);
    let id = crate::standards::git_text(repo.0.path(), &["rev-parse", "HEAD:a.rs"])
        .expect("git runs")
        .expect("the file has an id");
    let (folder, name) = id.trim().split_at(2);
    let object = repo.0.path().join(".git/objects").join(folder).join(name);
    fs::remove_file(object).expect("the object is loose");
    // Git lists a deleted file without reading it, so the old text is the first read.
    fs::remove_file(repo.0.path().join("a.rs")).expect("the file is there");
    let error = repo.check().expect_err("the old text is gone").to_string();
    assert!(error.starts_with("git cannot read a.rs of "), "{error}");
}
