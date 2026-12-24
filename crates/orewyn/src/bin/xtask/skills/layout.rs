//! Check 1: the layout of `skills/` and the two symlink folders.

use std::fs;
use std::path::Path;

use super::skill::{Skill, front_matter};

/// The line that starts the body of every skill.
pub const PREVIEW: &str = "Preview: this API changes before 0.7.3.";
const MAX_LINES: usize = 300;
const MAX_DESCRIPTION: usize = 1024;
/// The folders that hold one symlink for each skill.
pub const LINK_DIRS: [&str; 2] = [".claude/skills", ".agent/skills"];

pub fn check(root: &Path, skills: &[Skill], problems: &mut Vec<String>) {
    for skill in skills {
        one(skill, problems);
    }
    for dir in LINK_DIRS {
        links(root, dir, skills, problems);
    }
}

fn one(skill: &Skill, problems: &mut Vec<String>) {
    let at = |file: &str| format!("skills/{}/{file}", skill.name);
    if !skill.name.starts_with("orewyn-")
        || skill
            .name
            .chars()
            .any(|c| c.is_ascii_uppercase() || c == '_')
    {
        problems.push(format!(
            "{}: a skill name is kebab-case and starts with `orewyn-`; rename the folder",
            at("")
        ));
    }
    let text = skill.main();
    let Some((name, description, first)) = front_matter(text) else {
        problems.push(format!(
            "{}:1: SKILL.md has no front matter; start it with `---`, `name: {}`, `description: ...`, `---`",
            at("SKILL.md"),
            skill.name
        ));
        return;
    };
    if name != skill.name {
        problems.push(format!(
            "{}:2: the name `{name}` is not the folder name `{}`; set `name: {}`",
            at("SKILL.md"),
            skill.name,
            skill.name
        ));
    }
    if description.is_empty()
        || description.len() > MAX_DESCRIPTION
        || description.contains(['<', '>'])
    {
        problems.push(format!(
            "{}:3: the description must be one sentence of at most {MAX_DESCRIPTION} characters with no angle brackets (it has {})",
            at("SKILL.md"),
            description.len()
        ));
    }
    if first != PREVIEW {
        problems.push(format!(
            "{}: the first line of the body must be \"{PREVIEW}\"; add it after the front matter",
            at("SKILL.md")
        ));
    }
    let lines = text.lines().count();
    if lines > MAX_LINES {
        problems.push(format!(
            "{}: {lines} lines, at most {MAX_LINES}; move detail into reference/*.md",
            at("SKILL.md")
        ));
    }
    if !skill.dir.join("sources.toml").exists() {
        problems.push(format!(
            "{}: missing; list the files the skill teaches from, then run `cargo xtask skills --accept {}`",
            at("sources.toml"),
            skill.name
        ));
    }
}

fn links(root: &Path, dir: &str, skills: &[Skill], problems: &mut Vec<String>) {
    let folder = root.join(dir);
    let mut found: Vec<String> = fs::read_dir(&folder)
        .map(|d| {
            d.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    found.sort();
    for skill in skills {
        let link = folder.join(&skill.name);
        let want = format!("../../skills/{}", skill.name);
        match fs::read_link(&link) {
            Err(_) => problems.push(format!(
                "{dir}/{}: missing symlink; run `ln -s {want} {dir}/{}`",
                skill.name, skill.name
            )),
            Ok(target) if target.to_string_lossy() != want => problems.push(format!(
                "{dir}/{}: points at {} but must be the relative link {want}; recreate it",
                skill.name,
                target.display()
            )),
            Ok(_) if !link.join("SKILL.md").exists() => problems.push(format!(
                "{dir}/{}: the link is dangling; recreate it with `ln -sfn {want} {dir}/{}`",
                skill.name, skill.name
            )),
            Ok(_) => {}
        }
    }
    for extra in found
        .iter()
        .filter(|f| !skills.iter().any(|s| &s.name == *f))
    {
        problems.push(format!(
            "{dir}/{extra}: only the links of the skills may be here; remove it"
        ));
    }
}
