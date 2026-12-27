//! Template pools and their elements.

use std::rc::Rc;

use serde_json::Value;

use super::json::{full_id, int, list, path, text};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::math::java;

/// What a pool element places.
#[derive(Debug)]
pub enum ElementKind {
    /// A template; `legacy` also skips air when placed.
    Single {
        /// The template ID.
        template: String,
        /// `legacy_single_pool_element`.
        legacy: bool,
    },
    /// Several elements at one position.
    List(Vec<Element>),
    /// A placed feature.
    Feature(String),
    /// Nothing: it ends the search.
    Empty,
}

/// `StructurePoolElement`.
#[derive(Debug)]
pub struct Element {
    /// What it places.
    pub kind: ElementKind,
    /// Whether it keeps its shape instead of following the terrain.
    pub rigid: bool,
    /// The element as its JSON text in the pool, which a saved piece repeats.
    pub source: Box<str>,
}

/// `StructureTemplatePool`: the elements, each repeated by its weight.
#[derive(Debug)]
pub struct Pool {
    /// The elements in data order.
    pub elements: Vec<Rc<Element>>,
    /// The pool tried when none of these fits.
    pub fallback: String,
}

fn element(v: &Value, rigid: Option<bool>) -> Result<Element, DataError> {
    let what = "pool element";
    let rigid = rigid.unwrap_or_else(|| v["projection"].as_str() == Some("rigid"));
    let kind = match path(text(v, "element_type", what)?) {
        ty @ ("single_pool_element" | "legacy_single_pool_element") => ElementKind::Single {
            template: full_id(text(v, "location", what)?),
            legacy: ty.starts_with("legacy"),
        },
        "list_pool_element" => ElementKind::List(
            list(v, "elements", what)?
                .iter()
                .map(|e| element(e, Some(rigid)))
                .collect::<Result<_, _>>()?,
        ),
        "feature_pool_element" => ElementKind::Feature(full_id(text(v, "feature", what)?)),
        "empty_pool_element" => ElementKind::Empty,
        other => return Err(DataError::invalid(format!("pool element type {other}"))),
    };
    Ok(Element {
        kind,
        rigid,
        source: v.to_string().into(),
    })
}

/// The heaviest entry that vanilla's codec takes.
const MAX_WEIGHT: i32 = 150;
/// The most entries of a pool, each counted by its weight: far above vanilla's pools, and a
/// bound on the work of a press.
const MAX_ENTRIES: usize = 4096;

pub(super) fn parse_pool(json: &Value, id: &str) -> Result<Pool, DataError> {
    let mut elements = Vec::new();
    for entry in list(json, "elements", id)? {
        let one = Rc::new(element(&entry["element"], None)?);
        let weight = int(entry, "weight", id)?;
        if !(1..=MAX_WEIGHT).contains(&weight) {
            return Err(DataError::invalid(format!("pool {id}: weight {weight}")));
        }
        if elements.len() + java::index(weight) > MAX_ENTRIES {
            return Err(DataError::invalid(format!("pool {id}: too many entries")));
        }
        for _ in 0..weight {
            elements.push(Rc::clone(&one));
        }
    }
    Ok(Pool {
        elements,
        fallback: full_id(text(json, "fallback", id)?),
    })
}
