//! The tags that do not come from a pack, such as those of plugins. They add to the vanilla
//! tags, below the packs.

use std::io;
use std::path::Path;

use serde_json::Value;

use crate::content::{MAX_DOCUMENT, Reading};
use crate::{Content, Packs, VanillaFiles};

/// A tag file that is not in a pack.
#[derive(Debug, Clone, Copy)]
pub struct ExtraTag<'a> {
    /// The folder of the registry, such as `enchantment` or `worldgen/biome`.
    pub registry: &'a str,
    /// The full ID of the tag.
    pub id: &'a str,
    /// What the file says. It adds to the tag and never replaces one.
    pub json: &'a Value,
}

impl Content {
    /// As [`Content::load`], with the vanilla files already read into `files`, and with the
    /// tags of `extra` above the vanilla data and below the packs. Also gives the place in `extra` of each tag that is left out, and why.
    ///
    /// # Errors
    ///
    /// As [`Content::load`].
    pub fn load_with(
        version: &Path,
        files: &VanillaFiles,
        packs: &Packs,
        known: &dyn Fn(&str, &str) -> bool,
        extra: &[ExtraTag<'_>],
    ) -> io::Result<(Self, Vec<(usize, String)>)> {
        let mut reading = Reading::default();
        reading.vanilla(version, files, packs)?;
        let mut refused = Vec::new();
        for (at, tag) in extra.iter().enumerate() {
            if let Err(why) = reading.extra(tag, known) {
                refused.push((at, why));
            }
        }
        packs.each(
            |name| crate::classify::classify(name).is_some(),
            MAX_DOCUMENT,
            |name, found| reading.pack(name, found, known),
        );
        Ok((reading.finish(), refused))
    }
}

impl Reading {
    fn extra(
        &mut self,
        tag: &ExtraTag<'_>,
        known: &dyn Fn(&str, &str) -> bool,
    ) -> Result<(), String> {
        if !crate::tags::valid(tag.id) {
            return Err("its name is no ID".into());
        }
        if tag
            .json
            .get("replace")
            .is_some_and(|r| r != &Value::Bool(false))
        {
            return Err("it would replace a tag".into());
        }
        let (registry, id) = (tag.registry.to_owned(), tag.id.to_owned());
        self.tags.pack(registry, id, tag.json, known)?;
        self.mix(
            &format!("{}/{}", tag.registry, tag.id),
            Some(&tag.json.to_string().into_bytes()),
        );
        Ok(())
    }
}
