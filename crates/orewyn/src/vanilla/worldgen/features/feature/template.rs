//! `template`: a structure template placed as a feature (desert wells, sulfur springs).

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::Ctx;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::provider::{Weighted, bad};
use crate::vanilla::worldgen::features::template::{
    Placement, Processor, Template, parse_processors, place,
};
use crate::vanilla::worldgen::random::RandomSource;
use crate::vanilla::worldgen::structure::Rotation;

/// One entry of the template list.
struct Entry {
    template: Template,
    rotations: Vec<Rotation>,
}

/// The config of `template`.
pub struct TemplateFeature {
    templates: Weighted<Entry>,
    processors: Vec<Processor>,
}

fn rotation(v: &Value) -> Result<Rotation, DataError> {
    Ok(match v.as_str() {
        Some("none") => Rotation::None,
        Some("clockwise_90") => Rotation::Clockwise90,
        Some("180") => Rotation::Clockwise180,
        Some("counterclockwise_90") => Rotation::Counterclockwise90,
        _ => return Err(bad("template rotation")),
    })
}

impl TemplateFeature {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        let mut entries = Vec::new();
        for e in v["templates"].as_array().into_iter().flatten() {
            let data = &e["data"];
            let id = data["id"].as_str().ok_or_else(|| bad("template id"))?;
            let rotations = match data.get("rotations").and_then(Value::as_array) {
                Some(list) => list.iter().map(rotation).collect::<Result<_, _>>()?,
                None => Rotation::ALL.to_vec(),
            };
            let entry = Entry {
                template: Template::load(lib, id)?,
                rotations,
            };
            entries.push((entry, java::l2i(e["weight"].as_i64().unwrap_or(1))));
        }
        let processors = match v.get("processors") {
            Some(list) => parse_processors(lib, list)?,
            None => Vec::new(),
        };
        Ok(Self {
            templates: Weighted::new(entries),
            processors,
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let Some(entry) = self.templates.pick(ctx.random) else {
            return false;
        };
        let count = java::count(entry.rotations.len());
        if count == 0 {
            return false;
        }
        let index = java::index(ctx.random.next_int_bounded(count));
        let Some(&rotation) = entry.rotations.get(index) else {
            return false;
        };
        // Half the unrotated size back along the rotated -X and -Z axes centres the box.
        let size = entry.template.size();
        let x = rotation.apply([-(size[0] / 2), 0, 0]);
        let z = rotation.apply([0, 0, -(size[2] / 2)]);
        let at = [0, 1, 2].map(|i| origin[i] + x[i] + z[i]);
        let placement = Placement::new(rotation, &self.processors);
        place(ctx, &entry.template, at, &placement)
    }
}
