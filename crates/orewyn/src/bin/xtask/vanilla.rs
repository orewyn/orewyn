//! What the tasks that run Mojang's programs share: the EULA, the version, Java, and the
//! vanilla server that answers a file of cases.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use serde::Serialize;
use serde_json::Value;

use crate::reference::server::Server;
use crate::{flag_value, workspace_root};

/// Fails unless the caller accepts the Minecraft EULA. `what` needs it.
pub(crate) fn accept_eula(args: &[String], what: &str) -> Result<()> {
    ensure!(
        args.iter().any(|a| a == "--accept-eula"),
        "the {what} needs the Minecraft EULA (https://aka.ms/MinecraftEULA); \
         pass --accept-eula to accept it"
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
