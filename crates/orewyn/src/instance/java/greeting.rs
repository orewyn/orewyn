//! The files the edge shows players: the server list icon and the code of
//! conduct.

use std::fs::File;
use std::io::Read as _;
use std::path::Path;

use crate::config::{ConductSettings, Config, PackSettings};
use crate::edge::{CodeOfConduct, ResourcePack};
use anyhow::Context as _;

/// The most languages of the code of conduct.
const MAX_LANGUAGES: usize = 256;
/// The most bytes of one text: 32,767 characters of up to four bytes.
const MAX_BYTES: u64 = 4 * 32_767;

/// The files of the config, read once at the start.
#[derive(Clone)]
pub(crate) struct Greeting {
    pub(crate) favicon: Option<Vec<u8>>,
    pub(crate) code_of_conduct: Option<CodeOfConduct>,
    pub(crate) resource_pack: Option<ResourcePack>,
}

pub(crate) fn load(config: &Config) -> anyhow::Result<Greeting> {
    Ok(Greeting {
        favicon: config
            .favicon
            .as_deref()
            .map(crate::instance::java::favicon::load)
            .transpose()?,
        code_of_conduct: config
            .join
            .code_of_conduct
            .as_ref()
            .map(conduct)
            .transpose()?,
        resource_pack: config.join.resource_pack.as_ref().map(pack).transpose()?,
    })
}

fn pack(settings: &PackSettings) -> anyhow::Result<ResourcePack> {
    let PackSettings {
        url,
        sha1,
        id,
        timeout,
        ..
    } = settings;
    Ok(ResourcePack::new(url, sha1, *id, *timeout)?
        .required(settings.required)
        .prompt(settings.prompt.as_deref()))
}

/// Reads each `<language>.txt` of the folder, as vanilla does.
fn conduct(settings: &ConductSettings) -> anyhow::Result<CodeOfConduct> {
    let dir = &settings.dir;
    let failed = || format!("reading the code of conduct in {}", dir.display());
    let mut texts = Vec::new();
    for entry in std::fs::read_dir(dir).with_context(failed)? {
        let path = entry.with_context(failed)?.path();
        if path.extension().is_none_or(|e| e != "txt") {
            continue;
        }
        let Some(language) = path.file_stem().and_then(|n| n.to_str()) else {
            continue;
        };
        anyhow::ensure!(
            texts.len() < MAX_LANGUAGES,
            "{}: more than {MAX_LANGUAGES} languages",
            dir.display()
        );
        texts.push((language.to_owned(), read(&path)?));
    }
    CodeOfConduct::new(texts, settings.timeout).with_context(failed)
}

fn read(path: &Path) -> anyhow::Result<String> {
    let mut text = String::new();
    let read = File::open(path)
        .and_then(|f| f.take(MAX_BYTES + 1).read_to_string(&mut text))
        .with_context(|| format!("reading {}", path.display()))?;
    anyhow::ensure!(read as u64 <= MAX_BYTES, "{} is too long", path.display());
    Ok(without_formatting(&text))
}

/// Drops the legacy formatting codes, as vanilla does.
fn without_formatting(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let code = |n: &char| "0123456789abcdefklmnor".contains(n.to_ascii_lowercase());
        if c != '\u{a7}' || chars.next_if(code).is_none() {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn formatting_codes_are_dropped() {
        assert_eq!(
            super::without_formatting("\u{a7}cBe \u{a7}Lkind\u{a7}r \u{a7}z"),
            "Be kind \u{a7}z"
        );
    }
}
