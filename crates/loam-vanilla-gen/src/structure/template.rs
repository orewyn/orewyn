//! Structure templates, as `extract-data` converts them from the jar's `.nbt` files to JSON:
//! `size`, `palettes` (block states as text), `blocks` (x, y, z, state index) and `nbt`
//! (the block entity data of single blocks).

use std::path::Path;

use serde_json::Value;

use super::data::read_json;
use super::geom::{Direction, Pos};
use super::json::{full_id, path};
use crate::data::DataError;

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

fn jigsaw(pos: Pos, state: &str, nbt: &Value) -> Option<Jigsaw> {
    let orientation = state.split_once("orientation=")?.1;
    let orientation = orientation.split([',', ']']).next()?;
    let (front, top) = orientation.split_once('_')?;
    let (front, top) = (Direction::parse(front)?, Direction::parse(top)?);
    let id = |key: &str| full_id(nbt[key].as_str().unwrap_or("empty"));
    Some(Jigsaw {
        pos,
        front,
        top,
        rollable: match nbt["joint"].as_str() {
            Some(joint) => joint == "rollable",
            None => !front.is_horizontal(),
        },
        name: Some(id("name")),
        pool: id("pool"),
        target: id("target"),
        placement_priority: nbt["placement_priority"].as_i64().unwrap_or(0) as i32,
        selection_priority: nbt["selection_priority"].as_i64().unwrap_or(0) as i32,
    })
}

impl Template {
    /// Reads the size and jigsaws of a converted template.
    ///
    /// # Errors
    /// When the file is malformed.
    pub fn load(root: &Path, id: &str) -> Result<Self, DataError> {
        let file = root.join(format!("structure/{}.json", path(id)));
        // Vanilla's own pools name a few templates that the jar lacks; it places nothing
        // for them (`getOrEmpty`).
        if !file.exists() {
            return Ok(Self::default());
        }
        let json = read_json(&file)?;
        let bad = || DataError::invalid(format!("template {id}: malformed"));
        let number = |v: &Value| v.as_i64().and_then(|n| i32::try_from(n).ok());
        let size = |i: usize| number(&json["size"][i]).ok_or_else(bad);
        let size = [size(0)?, size(1)?, size(2)?];
        let palette = json["palettes"][0].as_array().ok_or_else(bad)?;
        let blocks = json["blocks"].as_array().ok_or_else(bad)?;
        let mut jigsaws = Vec::new();
        for entry in json["nbt"].as_array().ok_or_else(bad)? {
            let at = number(&entry[0]).ok_or_else(bad)? as usize * 4;
            let value = |i: usize| blocks.get(at + i).and_then(number).ok_or_else(bad);
            let state = palette
                .get(value(3)? as usize)
                .and_then(Value::as_str)
                .ok_or_else(bad)?;
            if state.starts_with("minecraft:jigsaw[") {
                let pos = [value(0)?, value(1)?, value(2)?];
                jigsaws.push(jigsaw(pos, state, &entry[1]).ok_or_else(bad)?);
            }
        }
        jigsaws.sort_by_key(|j| (j.pos[1], j.pos[0], j.pos[2]));
        Ok(Self { size, jigsaws })
    }
}
