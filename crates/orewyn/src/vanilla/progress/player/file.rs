//! Vanilla's `advancements/<uuid>.json`.

use serde_json::{Map, Value};

use super::Progress;
use crate::vanilla::progress::catalogue::AdvIdx;
use crate::vanilla::progress::{Catalogue, DATA_VERSION, Error, Id, Timestamp};

const VERSION: &str = "DataVersion";

impl Progress {
    /// Reads a player file. Criteria an advancement no longer has are dropped, as
    /// vanilla does; advancements the catalogue does not have are kept and saved
    /// again, so that a disabled plugin loses nothing.
    ///
    /// # Errors
    ///
    /// Fails when the text is not such a file.
    pub fn from_json(catalogue: &Catalogue, text: &str) -> Result<Self, Error> {
        let file: Map<String, Value> =
            serde_json::from_str(text).map_err(|source| Error::Json {
                context: "advancement progress".into(),
                source,
            })?;
        let mut progress = Self::new(catalogue);
        for (name, entry) in file {
            if name == VERSION {
                continue;
            }
            match Id::parse(&name).ok().and_then(|id| catalogue.find(&id)) {
                Some(adv) => progress.restore(catalogue, adv, &name, &entry)?,
                None => {
                    progress.unknown.insert(name, entry);
                }
            }
        }
        Ok(progress)
    }

    fn restore(
        &mut self,
        catalogue: &Catalogue,
        adv: AdvIdx,
        name: &str,
        entry: &Value,
    ) -> Result<(), Error> {
        let criteria = match entry.get("criteria") {
            None => return Ok(()),
            Some(Value::Object(map)) => map,
            Some(_) => return Err(Error::invalid(name, "`criteria` is not an object")),
        };
        for (criterion, time) in criteria {
            let time = time
                .as_str()
                .ok_or_else(|| Error::invalid(name, "a time is not a string"))?;
            let time = Timestamp::parse(time)?;
            if let Some(c) = catalogue.criterion_named(adv, criterion) {
                self.obtained.insert(c, time);
                self.changed.insert(adv);
            }
        }
        if self.recompute(catalogue, adv)
            && let Some(a) = catalogue.advancement(adv)
        {
            self.stale_roots.insert(a.root);
        }
        self.listen(catalogue, adv);
        Ok(())
    }

    /// The player file, as vanilla writes it.
    #[must_use]
    pub fn to_json(&self, catalogue: &Catalogue) -> String {
        let mut file: Map<String, Value> = self.unknown.clone().into_iter().collect();
        for (&c, time) in &self.obtained {
            let Some(criterion) = catalogue.criterion(c) else {
                continue;
            };
            let adv = criterion.advancement;
            let Some(a) = catalogue.advancement(adv) else {
                continue;
            };
            let entry = file.entry(a.id.as_str().to_owned()).or_insert_with(
                || serde_json::json!({ "criteria": {}, "done": self.is_done(adv) }),
            );
            if let Some(map) = entry.get_mut("criteria").and_then(Value::as_object_mut) {
                map.insert(criterion.name.to_string(), time.to_string().into());
            }
        }
        file.insert(VERSION.into(), DATA_VERSION.into());
        format!("{:#}", Value::Object(file))
    }
}
