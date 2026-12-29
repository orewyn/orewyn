//! What the tasks that run Mojang's programs share: the EULA, the version, Java, and the
//! vanilla server that answers a file of cases.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use serde::Serialize;
use serde_json::Value;

use crate::reference::server::Server;
use crate::{flag_value, workspace_root};

/// Fails unless the caller accepts the Minecraft EULA, with `--accept-eula` or with
/// `eula=true` in the `eula.txt` of the working folder. `what` needs it.
pub(crate) fn accept_eula(args: &[String], what: &str) -> Result<()> {
    accept_eula_in(Path::new("."), args, what)
}

fn accept_eula_in(dir: &Path, args: &[String], what: &str) -> Result<()> {
    let file = dir.join("eula.txt");
    ensure!(
        args.iter().any(|a| a == "--accept-eula")
            || fs::read_to_string(&file).is_ok_and(|t| orewyn::config::eula_accepted(&t)),
        "the {what} needs the Minecraft EULA (https://aka.ms/MinecraftEULA); \
         pass --accept-eula to accept it, or set eula=true in {}",
        file.display()
    );
    Ok(())
}

/// `--java`, `$JAVA` or `java`.
pub(crate) fn java(args: &[String]) -> String {
    flag_value(args, "--java")
        .map(String::from)
        .or_else(|| std::env::var("JAVA").ok())
        .unwrap_or_else(|| "java".to_owned())
}

/// `--version`, or the release that the schema targets.
pub(crate) fn version(args: &[String], root: &Path) -> Result<String> {
    flag_value(args, "--version").map_or_else(
        || crate::reference::target_version(root),
        |v| Ok(v.to_owned()),
    )
}

/// The downloaded server of `version`; fails when `extract-data` has not fetched it.
pub(crate) fn server_jar(root: &Path, version: &str) -> Result<PathBuf> {
    let jar = root.join(".cache").join(format!("server-{version}.jar"));
    ensure!(
        jar.exists(),
        "{} not found: run `cargo xtask extract-data` first",
        jar.display()
    );
    Ok(jar)
}

/// Removes `dir`, so that nothing of an earlier run is left in it.
pub(crate) fn remove(dir: &Path) -> Result<()> {
    crate::files::remove_dir(dir).with_context(|| format!("removing {}", dir.display()))
}

/// A vanilla server on a fresh world that answers the `cases.json` of a test folder.
pub(crate) struct Recorder {
    pub(crate) root: PathBuf,
    pub(crate) version: String,
    pub(crate) cases: Value,
    pub(crate) server: Server,
    tests: PathBuf,
}

impl Recorder {
    /// Starts the server for the folder `tests`, with lines for `server.properties`. The
    /// world stands in `.cache/<name>-<version>`.
    pub(crate) fn start(args: &[String], name: &str, tests: &str, extra: &str) -> Result<Self> {
        accept_eula(args, "vanilla server")?;
        let root = workspace_root();
        let version = version(args, &root)?;
        let tests = root.join(tests);
        let cases = serde_json::from_str(&fs::read_to_string(tests.join("cases.json"))?)?;
        let cache = root.join(".cache");
        let dir = cache.join(format!("{name}-{version}"));
        remove(&dir)?;
        let jar = cache.join(format!("server-{version}.jar"));
        let server = Server::start(&java(args), &jar, &dir, 0, extra)?;
        Ok(Self {
            root,
            version,
            cases,
            server,
            tests,
        })
    }

    /// Stops the server and writes `recording.json`, unless recording failed.
    pub(crate) fn finish(mut self, recording: Result<impl Serialize>) -> Result<()> {
        self.server.stop()?;
        let out = self.tests.join("recording.json");
        fs::write(&out, serde_json::to_string_pretty(&recording?)? + "\n")?;
        eprintln!("wrote {}", out.display());
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "tests fail loudly")]
mod tests {
    use super::*;

    #[test]
    fn eula_txt_of_the_folder_answers_for_the_flag() {
        for (text, accepted) in [
            (Some("#By changing this...\neula=true\n"), true),
            (Some("eula=TRUE\r\n"), true),
            (Some("eula=false\n"), false),
            (Some(""), false),
            (None, false),
        ] {
            let dir = tempfile::tempdir().unwrap();
            if let Some(text) = text {
                fs::write(dir.path().join("eula.txt"), text).unwrap();
            }
            let answer = accept_eula_in(dir.path(), &[], "vanilla server");
            assert_eq!(answer.is_ok(), accepted, "{text:?}");
            if let Err(why) = answer {
                let why = why.to_string();
                for part in ["eula.txt", "--accept-eula", "https://aka.ms/MinecraftEULA"] {
                    assert!(why.contains(part), "{why}");
                }
            }
            let flag = ["--accept-eula".to_owned()];
            assert!(accept_eula_in(dir.path(), &flag, "vanilla server").is_ok());
        }
    }

    #[test]
    fn an_eula_txt_that_cannot_be_read_accepts_nothing() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("eula.txt")).unwrap();
        assert!(accept_eula_in(dir.path(), &[], "vanilla server").is_err());
    }
}
