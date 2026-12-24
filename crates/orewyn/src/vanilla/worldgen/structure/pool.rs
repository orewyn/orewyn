//! Template pools and their elements.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::rc::Rc;

use serde_json::Value;

use super::data::read_json;
use super::geom::{BBox, Direction, Pos, Rotation};
use super::json::{full_id, int, list, path, text};
use super::template::{Jigsaw, Template};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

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

/// The pools and templates of one data directory, loaded on first use.
pub struct Library {
    pub(super) root: PathBuf,
    pools: RefCell<BTreeMap<String, Option<Rc<Pool>>>>,
    templates: RefCell<BTreeMap<String, Rc<Template>>>,
    max_sizes: RefCell<BTreeMap<String, i32>>,
    pub(super) tags: RefCell<BTreeMap<String, Rc<BTreeSet<String>>>>,
}

impl Library {
    /// A library over `data/vanilla/<version>/data/minecraft`.
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            pools: RefCell::default(),
            templates: RefCell::default(),
            max_sizes: RefCell::default(),
            tags: RefCell::default(),
        }
    }

    /// The pool `id`, or `None` when the data has none.
    ///
    /// # Errors
    /// When the file is malformed.
    pub fn pool(&self, id: &str) -> Result<Option<Rc<Pool>>, DataError> {
        if let Some(p) = self.pools.borrow().get(id) {
            return Ok(p.clone());
        }
        let file = self
            .root
            .join(format!("worldgen/template_pool/{}.json", path(id)));
        let pool = if file.exists() {
            let json = read_json(&file)?;
            let mut elements = Vec::new();
            for entry in list(&json, "elements", id)? {
                let one = Rc::new(element(&entry["element"], None)?);
                for _ in 0..int(entry, "weight", id)? {
                    elements.push(Rc::clone(&one));
                }
            }
            Some(Rc::new(Pool {
                elements,
                fallback: full_id(text(&json, "fallback", id)?),
            }))
        } else {
            None
        };
        self.pools.borrow_mut().insert(id.to_owned(), pool.clone());
        Ok(pool)
    }

    /// The template `id`.
    ///
    /// # Errors
    /// When the file is missing or malformed.
    pub fn template(&self, id: &str) -> Result<Rc<Template>, DataError> {
        if let Some(t) = self.templates.borrow().get(id) {
            return Ok(Rc::clone(t));
        }
        let t = Rc::new(Template::load(&self.root, id)?);
        self.templates
            .borrow_mut()
            .insert(id.to_owned(), Rc::clone(&t));
        Ok(t)
    }

    /// `getBoundingBox` of a non-empty element placed at `pos`.
    ///
    /// # Errors
    /// When a template cannot be read.
    pub fn bounding_box(
        &self,
        element: &Element,
        pos: Pos,
        rotation: Rotation,
    ) -> Result<BBox, DataError> {
        Ok(match &element.kind {
            ElementKind::Single { template, .. } => {
                rotation.template_box(pos, self.template(template)?.size)
            }
            ElementKind::List(parts) => {
                let mut all: Option<BBox> = None;
                for part in parts
                    .iter()
                    .filter(|p| !matches!(p.kind, ElementKind::Empty))
                {
                    let b = self.bounding_box(part, pos, rotation)?;
                    all = Some(all.map_or(b, |a| a.union(b)));
                }
                all.ok_or_else(|| DataError::invalid("empty list element"))?
            }
            ElementKind::Feature(_) | ElementKind::Empty => BBox { min: pos, max: pos },
        })
    }

    /// `getShuffledJigsawBlocks`: the jigsaws of an element at `pos`, shuffled, then ordered
    /// by selection priority.
    ///
    /// # Errors
    /// When a template cannot be read.
    pub fn jigsaws(
        &self,
        element: &Element,
        pos: Pos,
        rotation: Rotation,
        random: &mut LegacyRandom,
    ) -> Result<Vec<Jigsaw>, DataError> {
        Ok(match &element.kind {
            ElementKind::Single { template, .. } => {
                let template = self.template(template)?;
                let mut out: Vec<Jigsaw> = template
                    .jigsaws
                    .iter()
                    .map(|j| Jigsaw {
                        pos: super::geom::add(rotation.apply(j.pos), pos),
                        front: rotation.turn(j.front),
                        top: rotation.turn(j.top),
                        ..j.clone()
                    })
                    .collect();
                random.shuffle(&mut out);
                out.sort_by_key(|j| std::cmp::Reverse(j.selection_priority));
                out
            }
            ElementKind::List(parts) => match parts.first() {
                Some(first) => self.jigsaws(first, pos, rotation, random)?,
                None => Vec::new(),
            },
            ElementKind::Feature(_) => vec![Jigsaw {
                pos,
                front: Direction::Down,
                top: Direction::South,
                rollable: true,
                name: None,
                pool: "minecraft:empty".to_owned(),
                target: "minecraft:empty".to_owned(),
                placement_priority: 0,
                selection_priority: 0,
            }],
            ElementKind::Empty => Vec::new(),
        })
    }

    /// `getMaxSize`: the tallest element of a pool.
    ///
    /// # Errors
    /// When a pool or a template cannot be read.
    pub fn max_height(&self, id: &str) -> Result<i32, DataError> {
        if let Some(&h) = self.max_sizes.borrow().get(id) {
            return Ok(h);
        }
        let mut height = 0;
        if let Some(pool) = self.pool(id)? {
            for e in &pool.elements {
                if !matches!(e.kind, ElementKind::Empty) {
                    let b = self.bounding_box(e, [0; 3], Rotation::None)?;
                    height = height.max(b.y_span());
                }
            }
        }
        self.max_sizes.borrow_mut().insert(id.to_owned(), height);
        Ok(height)
    }
}
