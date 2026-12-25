//! What assembly reads of a structure template, in the JSON that `extract-data` writes
//! (ADR 0211): `size`, `palette` or `palettes`, and `blocks` with `pos`, `state` and `nbt`.

use crate::vanilla::worldgen::math::java;
use std::path::Path;

use serde_json::Value;

use super::data::read_json;
use super::geom::{Direction, Pos};
use super::json::full_id;
use crate::vanilla::worldgen::data::{DataError, vanilla_name};

/// One jigsaw block of a template, in template coordinates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Jigsaw {
    /// The position.
    pub pos: Pos,
    /// The face it connects with.
    pub front: Direction,
    /// Its top, which an aligned joint matches.
    pub top: Direction,
    /// Whether the joint may turn.
    pub rollable: bool,
    /// The name others target; `None` accepts any.
    pub name: Option<String>,
    /// The pool it draws from.
    pub pool: String,
    /// The name it looks for.
    pub target: String,
    /// The order in which its child is expanded.
    pub placement_priority: i32,
    /// The order in which it is tried.
    pub selection_priority: i32,
}

/// What assembly needs of a template.
#[derive(Clone, Debug, Default)]
pub struct Template {
    /// Width, height and depth.
    pub size: Pos,
    /// The jigsaw blocks, ordered by y, x, z.
    pub jigsaws: Vec<Jigsaw>,
}

/// `key` of a palette entry, in either spelling that templates use.
fn either<'a>(entry: &'a Value, old: &str, new: &str) -> &'a Value {
    if entry[old].is_null() {
        &entry[new]
    } else {
        &entry[old]
    }
}

/// `nbt` is the block's data as typed JSON.
fn jigsaw(pos: Pos, state: &Value, nbt: &Value) -> Option<Jigsaw> {
    let nbt = &nbt["compound"];
    let orientation = either(state, "Properties", "properties")["orientation"].as_str()?;
    let (front, top) = orientation.split_once('_')?;
    let (front, top) = (Direction::parse(front)?, Direction::parse(top)?);
    let id = |key: &str| full_id(nbt[key]["string"].as_str().unwrap_or("empty"));
    Some(Jigsaw {
        pos,
        front,
        top,
        rollable: match nbt["joint"]["string"].as_str() {
            Some(joint) => joint == "rollable",
            None => !front.is_horizontal(),
        },
        name: Some(id("name")),
        pool: id("pool"),
        target: id("target"),
        placement_priority: java::l2i(nbt["placement_priority"]["int"].as_i64().unwrap_or(0)),
        selection_priority: java::l2i(nbt["selection_priority"]["int"].as_i64().unwrap_or(0)),
    })
}

impl Template {
    /// Reads the size and jigsaws of a converted template.
    ///
    /// # Errors
    /// When the file is malformed.
    pub fn load(root: &Path, id: &str) -> Result<Self, DataError> {
        let Some(name) = vanilla_name(id) else {
            return Ok(Self::default());
        };
        let file = root.join(format!("structure/{name}.json"));
        // Vanilla's own pools name a few templates that the jar lacks; it places nothing
        // for them (`getOrEmpty`).
        if !file.exists() {
            return Ok(Self::default());
        }
        Self::parse(&read_json(&file)?, id)
    }

    /// Reads the size and jigsaws of the JSON of the template `id`.
    ///
    /// # Errors
    /// When it is malformed.
    pub fn parse(json: &Value, id: &str) -> Result<Self, DataError> {
        let bad = || DataError::invalid(format!("template {id}: malformed"));
        let number = |v: &Value| v.as_i64().and_then(|n| i32::try_from(n).ok());
        let size = |i: usize| number(&json["size"][i]).ok_or_else(bad);
        let size = [size(0)?, size(1)?, size(2)?];
        let palette = if json["palette"].is_null() {
            &json["palettes"][0]
        } else {
            &json["palette"]
        };
        let palette = palette.as_array().ok_or_else(bad)?;
        let mut jigsaws = Vec::new();
        for block in json["blocks"].as_array().ok_or_else(bad)? {
            let state = number(&block["state"])
                .and_then(|i| palette.get(java::index(i)))
                .ok_or_else(bad)?;
            if either(state, "Name", "id") != "minecraft:jigsaw" {
                continue;
            }
            let at = |i: usize| number(&block["pos"][i]).ok_or_else(bad);
            let pos = [at(0)?, at(1)?, at(2)?];
            jigsaws.push(jigsaw(pos, state, &block["nbt"]).ok_or_else(bad)?);
        }
        jigsaws.sort_by_key(|j| (j.pos[1], j.pos[0], j.pos[2]));
        Ok(Self { size, jigsaws })
    }
}
