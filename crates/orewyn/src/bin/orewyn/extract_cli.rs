//! `orewyn extract-data`: makes the vanilla data of the release that this program is
//! made for, once the Minecraft EULA is accepted.

use std::io::{IsTerminal as _, Write as _};
use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use orewyn::config::Config;

const USAGE: &str = "usage: orewyn extract-data [--config <file>] [--java <path>] [--accept-eula]";

const NEEDS: &str = "extract-data downloads the official server jar of Minecraft from Mojang and \
runs it, which needs the Minecraft EULA (https://aka.ms/MinecraftEULA)";

#[derive(Default)]
struct Words {
    config: Option<PathBuf>,
    java: Option<String>,
    accepted: bool,
}

pub(crate) fn run(words: impl Iterator<Item = String>) -> anyhow::Result<()> {
    let words = parse(words)?;
    let config = words
        .config
        .unwrap_or_else(|| PathBuf::from(super::DEFAULT_CONFIG));
    // Only read: a start writes a missing config file, and `import` needs it absent.
    let data = if config.exists() {
        Config::load(&config)
            .with_context(|| format!("loading {}", config.display()))?
            .data_dir
    } else {
        Config::default().data_dir
    };
    accept_eula(words.accepted)?;
    let java = orewyn::extract::java_command(words.java.as_deref());
    let out = orewyn::extract::extract(&orewyn::extract::Request {
        version: Some(orewyn::version::VERSION_NAME),
        java: &java,
        cache: Path::new(".cache"),
        data: &data,
        // A step that cannot be shown does not stop the extraction.
        progress: &|step| drop(writeln!(std::io::stderr(), "{step}")),
    })?;
    writeln!(std::io::stdout(), "wrote {}", out.display())?;
    Ok(())
}

fn parse(mut words: impl Iterator<Item = String>) -> anyhow::Result<Words> {
    let mut out = Words::default();
    while let Some(word) = words.next() {
        match word.as_str() {
            "--config" => out.config = Some(PathBuf::from(words.next().context(USAGE)?)),
            "--java" => out.java = Some(words.next().context(USAGE)?),
            "--accept-eula" => out.accepted = true,
            _ => bail!(USAGE),
        }
    }
    Ok(out)
}

/// `--accept-eula`, `eula=true` in `./eula.txt`, or a yes at the terminal.
fn accept_eula(flag: bool) -> anyhow::Result<()> {
    let file = std::fs::read_to_string("eula.txt");
    if flag || file.is_ok_and(|t| orewyn::config::eula_accepted(&t)) {
        return Ok(());
    }
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        let mut terminal = std::io::stderr();
        write!(terminal, "{NEEDS}.\nDo you accept it? [y/N] ")?;
        terminal.flush()?;
        let mut answer = String::new();
        stdin.read_line(&mut answer)?;
        if matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
            return Ok(());
        }
    }
    bail!("{NEEDS}; pass --accept-eula to accept it, or set eula=true in ./eula.txt")
}
