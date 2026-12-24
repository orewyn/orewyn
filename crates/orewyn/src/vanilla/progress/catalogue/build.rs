//! Assembling a catalogue from advancement files.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value;

use super::parse::{self, Parsed};
use super::{AdvIdx, Advancement, Catalogue, CritIdx, Criterion, index, layout};
use crate::vanilla::progress::predicate::Compiler;
use crate::vanilla::progress::tags::read_dir;
use crate::vanilla::progress::{Error, Id, Tags};

/// Deepest tree accepted, so that walks over it cannot exhaust the stack.
const MAX_DEPTH: usize = 256;

impl Catalogue {
    /// Loads the advancements and tags of an extraction
    /// (`data/vanilla/<version>`).
    ///
    /// # Errors
    ///
    /// Fails when there is no `advancement` directory or a file is not an
    /// advancement.
    pub fn load(vanilla_dir: &Path) -> Result<Self, Error> {
        crate::extraction::check(vanilla_dir)?;
        let data = vanilla_dir.join("data/minecraft");
        let dir = data.join("advancement");
        if !dir.is_dir() {
            return Err(Error::invalid(
                dir.display().to_string(),
                "missing: run `cargo xtask extract-data`",
            ));
        }
        let tags = Tags::load(&data.join("tags"))?;
        let mut files = Vec::new();
        read_dir(&dir, "", &mut |name, value| {
            files.push((Id::parse(name)?, value));
            Ok(())
        })?;
        Self::from_json(files, &tags)
    }

    /// Builds a catalogue from advancement JSON, vanilla's and a plugin's alike.
    ///
    /// # Errors
    ///
    /// Fails on a duplicate identifier, a file that is not an advancement, a
    /// missing parent or a parent chain that loops.
    pub fn from_json(
        files: impl IntoIterator<Item = (Id, Value)>,
        tags: &Tags,
    ) -> Result<Self, Error> {
        let mut sorted = BTreeMap::new();
        for (id, value) in files {
            if sorted.insert(id.clone(), value).is_some() {
                return Err(Error::invalid(id.as_str(), "defined twice"));
            }
        }
        let mut unsupported = BTreeSet::new();
        let mut parsed = Vec::with_capacity(sorted.len());
        for (id, value) in sorted {
            let mut found = BTreeSet::new();
            let mut compiler = Compiler {
                tags,
                context: id.as_str(),
                unsupported: &mut found,
            };
            let adv = parse::advancement(&mut compiler, &value)?;
            for (_, trigger, pred) in &adv.criteria {
                note(&mut unsupported, *trigger, pred);
            }
            parsed.push((id, adv));
        }
        assemble(parsed, unsupported)
    }
}

/// Records each unsupported part under the trigger it belongs to.
fn note(
    out: &mut BTreeSet<String>,
    trigger: crate::vanilla::progress::Trigger,
    pred: &crate::vanilla::progress::predicate::Pred,
) {
    pred.visit(&mut |part| {
        out.insert(format!("{}: {part}", trigger.name()));
    });
}

fn index_of(n: usize) -> Result<u32, Error> {
    u32::try_from(n).map_err(|_| Error::invalid("catalogue", "too large"))
}

fn assemble(parsed: Vec<(Id, Parsed)>, unsupported: BTreeSet<String>) -> Result<Catalogue, Error> {
    let mut by_id = BTreeMap::new();
    for (i, (id, _)) in parsed.iter().enumerate() {
        by_id.insert(id.clone(), AdvIdx(index_of(i)?));
    }
    let mut advancements = Vec::with_capacity(parsed.len());
    let mut criteria = Vec::new();
    for (i, (id, p)) in parsed.into_iter().enumerate() {
        let me = AdvIdx(index_of(i)?);
        let first = index_of(criteria.len())?;
        let parent =
            match p.parent {
                Some(parent) => Some(*by_id.get(&parent).ok_or_else(|| {
                    Error::invalid(id.as_str(), format!("unknown parent {parent}"))
                })?),
                None => None,
            };
        for (name, trigger, conditions) in p.criteria {
            criteria.push(Criterion {
                advancement: me,
                name,
                trigger,
                conditions,
            });
        }
        let group = |g: Vec<u32>| g.into_iter().map(|c| CritIdx(first + c)).collect();
        advancements.push(Advancement {
            id,
            parent,
            children: Vec::new(),
            root: me,
            requirements: p.requirements.into_iter().map(group).collect(),
            rewards: p.rewards,
            display: p.display,
            position: (0.0, 0.0),
            criteria: first..index_of(criteria.len())?,
        });
    }
    link(&mut advancements)?;
    let mut shown = vec![false; advancements.len()];
    for a in &advancements {
        if let Some(s) = shown.get_mut(a.root.index()) {
            *s |= a.display.is_some();
        }
    }
    layout::run(&mut advancements);
    Ok(Catalogue {
        index: index::build(&criteria),
        advancements,
        criteria,
        by_id,
        unsupported,
        shown,
    })
}

/// Sets children and roots.
fn link(advancements: &mut [Advancement]) -> Result<(), Error> {
    for i in 0..advancements.len() {
        let me = AdvIdx(index_of(i)?);
        let (mut root, mut depth) = (me, 0);
        while let Some(up) = advancements.get(root.index()).and_then(|a| a.parent) {
            root = up;
            depth += 1;
            if depth > MAX_DEPTH {
                let id = advancements.get(i).map_or("", |a| a.id.as_str());
                return Err(Error::invalid(id, "parents loop or nest too deep"));
            }
        }
        let parent = advancements.get(i).and_then(|a| a.parent);
        if let Some(a) = advancements.get_mut(i) {
            a.root = root;
        }
        if let Some(p) = parent.and_then(|p| advancements.get_mut(p.index())) {
            p.children.push(me);
        }
    }
    Ok(())
}
