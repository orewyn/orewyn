//! The pools and templates that assembly reads, of the data packs and of one data directory.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use orewyn_shared::world::behaviour::DataPacks;
use serde_json::Value;

use super::data::read_json;
use super::geom::{BBox, Direction, Pos, Rotation};
use super::pool::{Element, ElementKind, Pool, parse_pool};
use super::template::{Jigsaw, Template};
use crate::vanilla::worldgen::data::{DataError, packed, vanilla_name};
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// The pools and templates of one data directory, loaded on first use.
pub struct Library {
    pub(super) root: PathBuf,
    /// The data packs that win over `root`.
    packs: Option<Arc<dyn DataPacks>>,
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
            packs: None,
            pools: RefCell::default(),
            templates: RefCell::default(),
            max_sizes: RefCell::default(),
            tags: RefCell::default(),
        }
    }

    /// The same library, with the pools and templates of `packs` in front.
    #[must_use]
    pub fn with_packs(mut self, packs: Arc<dyn DataPacks>) -> Self {
        self.packs = Some(packs);
        self
    }

    fn pool_json(&self, id: &str) -> Result<Option<Value>, DataError> {
        if let Some(found) = packed(self.packs.as_ref(), "worldgen/template_pool", id) {
            return found.map(Some);
        }
        let file = vanilla_name(id).map(|name| {
            self.root
                .join(format!("worldgen/template_pool/{name}.json"))
        });
        match file {
            Some(file) if file.exists() => read_json(&file).map(Some),
            _ => Ok(None),
        }
    }

    /// The pool `id`, or `None` when neither the data packs nor the data have one.
    ///
    /// # Errors
    /// When the file is malformed.
    pub fn pool(&self, id: &str) -> Result<Option<Rc<Pool>>, DataError> {
        if let Some(p) = self.pools.borrow().get(id) {
            return Ok(p.clone());
        }
        let pool = match self.pool_json(id)? {
            Some(json) => Some(Rc::new(parse_pool(&json, id)?)),
            None => None,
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
        let t = Rc::new(match packed(self.packs.as_ref(), "structure", id) {
            Some(json) => Template::parse(&json?, id)?,
            None => Template::load(&self.root, id)?,
        });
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
