//! One skill folder: its text, front matter and code blocks.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;

/// A fenced block of a `SKILL.md` or of a file under `reference/`.
pub struct Block {
    /// The fence info, such as `rust`, `rust,ignore`, `toml manifest` or `sh`.
    pub info: String,
    /// The lines of the block, without the fences.
    pub lines: Vec<String>,
    /// The line of the opening fence, counted from 1.
    pub line: usize,
    /// The file that holds it, relative to the skill folder.
    pub file: String,
}

/// A skill and the text of its markdown files.
pub struct Skill {
    /// The folder name.
    pub name: String,
    /// The folder.
    pub dir: PathBuf,
    /// `(relative path, text)` of `SKILL.md` and every `.md` under `reference/`.
    pub docs: Vec<(String, String)>,
}

impl Skill {
    /// Reads the skill in `dir`.
    pub fn load(dir: &Path) -> Result<Self> {
        let name = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut docs = Vec::new();
        if let Ok(text) = fs::read_to_string(dir.join("SKILL.md")) {
            docs.push(("SKILL.md".to_owned(), text));
        }
        let reference = dir.join("reference");
        if let Ok(entries) = fs::read_dir(&reference) {
            let mut files: Vec<_> = entries.flatten().map(|e| e.path()).collect();
            files.sort();
            for path in files
                .iter()
                .filter(|p| p.extension().is_some_and(|e| e == "md"))
            {
                let rel = format!(
                    "reference/{}",
                    path.file_name().unwrap_or_default().to_string_lossy()
                );
                docs.push((rel, fs::read_to_string(path)?));
            }
        }
        Ok(Self {
            name,
            dir: dir.to_path_buf(),
            docs,
        })
    }

    /// The text of `SKILL.md`, or empty.
    pub fn main(&self) -> &str {
        self.docs.first().map_or("", |(_, t)| t.as_str())
    }

    /// Every fenced block of every markdown file.
    pub fn blocks(&self) -> Vec<Block> {
        let mut out = Vec::new();
        for (file, text) in &self.docs {
            let mut lines = text.lines().enumerate();
            while let Some((n, line)) = lines.next() {
                let Some(info) = line.strip_prefix("```") else {
                    continue;
                };
                let body: Vec<String> = lines
                    .by_ref()
                    .map(|(_, l)| l)
                    .take_while(|l| !l.starts_with("```"))
                    .map(str::to_owned)
                    .collect();
                out.push(Block {
                    info: info.trim().to_owned(),
                    lines: body,
                    line: n + 1,
                    file: file.clone(),
                });
            }
        }
        out
    }

    /// All the prose and code of the skill as one string, for the name checks.
    pub fn text(&self) -> String {
        self.docs
            .iter()
            .map(|(_, t)| t.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// The skills of `skills/`, sorted by name.
pub fn load_all(root: &Path) -> Result<Vec<Skill>> {
    let mut dirs: Vec<PathBuf> = fs::read_dir(root.join("skills"))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    dirs.iter().map(|d| Skill::load(d)).collect()
}

/// The front matter of a `SKILL.md`: `(name, description, first body line)`.
pub fn front_matter(text: &str) -> Option<(String, String, String)> {
    let mut lines = text.lines();
    if lines.next()? != "---" {
        return None;
    }
    let (mut name, mut description) = (String::new(), String::new());
    for line in lines.by_ref() {
        if line == "---" {
            break;
        }
        if let Some(v) = line.strip_prefix("name:") {
            v.trim().clone_into(&mut name);
        } else if let Some(v) = line.strip_prefix("description:") {
            v.trim().trim_matches('"').clone_into(&mut description);
        }
    }
    let first = lines.find(|l| !l.trim().is_empty()).unwrap_or_default();
    Some((name, description, first.to_owned()))
}
