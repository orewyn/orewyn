//! The registry of placed and configured features, read from the worldgen data on demand.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use serde_json::Value;

use super::feature::Feature;
use super::jigsaw::PoolElement;
use super::modifier::Modifier;
use super::provider::bad;
use super::region::Shared;
use super::state_provider::StateProvider;
use super::template::Template;
use crate::blocks::VanillaBlocks;
use crate::worldgen::data::{DataError, WorldgenData, ids};
use crate::worldgen::structure::Element;

/// A feature with its placement modifiers.
pub struct PlacedFeature {
    /// The name of the feature, when it has one (`minecraft:ore_coal_upper`).
    pub name: Option<String>,
    /// The configured feature.
    pub feature: Arc<Feature>,
    /// The placement modifiers, in order.
    pub modifiers: Vec<Modifier>,
}

/// The settings of pool elements, by their data and projection.
type PoolElements = BTreeMap<(Box<str>, bool), Arc<PoolElement>>;

/// Everything features read from the data.
pub struct Library {
    /// The shared registries.
    pub shared: Arc<Shared>,
    data: WorldgenData,
    placed: Mutex<BTreeMap<String, Arc<PlacedFeature>>>,
    configured: Mutex<BTreeMap<String, Arc<Feature>>>,
    biome_sets: Mutex<BTreeMap<String, BTreeSet<String>>>,
    /// Structure templates that pieces place, and the settings of pool elements by their
    /// data and projection.
    templates: Mutex<BTreeMap<String, Arc<Template>>>,
    pool_elements: Mutex<PoolElements>,
    /// The block families, for the shape updates of placed structure templates.
    blocks: OnceLock<Result<VanillaBlocks, String>>,
    /// Names of feature types that are not implemented and were reached.
    pub unsupported: Mutex<BTreeSet<String>>,
}

impl Library {
    /// A library over the worldgen data.
    #[must_use]
    pub fn new(shared: Arc<Shared>, data: WorldgenData) -> Self {
        Self {
            shared,
            data,
            placed: Mutex::default(),
            configured: Mutex::default(),
            biome_sets: Mutex::default(),
            templates: Mutex::default(),
            pool_elements: Mutex::default(),
            blocks: OnceLock::new(),
            unsupported: Mutex::default(),
        }
    }

    /// The worldgen data.
    #[must_use]
    pub fn data(&self) -> &WorldgenData {
        &self.data
    }

    /// The block families, read once.
    pub(super) fn blocks(&self) -> Result<&VanillaBlocks, DataError> {
        self.blocks
            .get_or_init(|| VanillaBlocks::load(self.data.vanilla_dir()).map_err(|e| e.to_string()))
            .as_ref()
            .map_err(|e| DataError::invalid(e.clone()))
    }

    /// The structure template `id`, read once.
    pub(super) fn template(&self, id: &str) -> Result<Arc<Template>, DataError> {
        let lock = || {
            self.templates
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
        };
        if let Some(found) = lock().get(id) {
            return Ok(Arc::clone(found));
        }
        let made = Arc::new(Template::load(self, id)?);
        lock().insert(id.to_owned(), Arc::clone(&made));
        Ok(made)
    }

    /// The settings of a single pool element, read once.
    pub(super) fn pool_element(
        &self,
        element: &Element,
        legacy: bool,
    ) -> Result<Arc<PoolElement>, DataError> {
        let lock = || {
            self.pool_elements
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
        };
        let key = (element.source.clone(), element.rigid);
        if let Some(found) = lock().get(&key) {
            return Ok(Arc::clone(found));
        }
        let made = Arc::new(PoolElement::load(self, element, legacy)?);
        lock().insert(key, Arc::clone(&made));
        Ok(made)
    }

    /// A placed feature from a name or an inline object.
    ///
    /// # Errors
    /// When the data is missing or malformed.
    pub fn placed_from(&self, v: &Value) -> Result<Arc<PlacedFeature>, DataError> {
        match v {
            Value::String(name) => self.placed(name),
            _ => self.parse_placed(None, v),
        }
    }

    /// The placed feature of a name.
    ///
    /// # Errors
    /// When the data is missing or malformed.
    pub fn placed(&self, name: &str) -> Result<Arc<PlacedFeature>, DataError> {
        if let Some(hit) = self
            .placed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(name)
        {
            return Ok(Arc::clone(hit));
        }
        let json = self.data.read("placed_feature", name)?;
        let parsed = self.parse_placed(Some(name.to_owned()), &json)?;
        self.placed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(name.to_owned(), Arc::clone(&parsed));
        Ok(parsed)
    }

    fn parse_placed(
        &self,
        name: Option<String>,
        v: &Value,
    ) -> Result<Arc<PlacedFeature>, DataError> {
        let feature = self.configured_from(&v["feature"])?;
        let modifiers = v["placement"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|m| Modifier::parse(&self.shared.registry, m))
            .collect::<Result<_, _>>()?;
        Ok(Arc::new(PlacedFeature {
            name,
            feature,
            modifiers,
        }))
    }

    /// A configured feature from a name or an inline object.
    ///
    /// # Errors
    /// When the data is missing or malformed.
    pub fn configured_from(&self, v: &Value) -> Result<Arc<Feature>, DataError> {
        match v {
            Value::String(name) => {
                if let Some(hit) = self
                    .configured
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .get(name)
                {
                    return Ok(Arc::clone(hit));
                }
                let json = self.data.read("feature", name)?;
                let parsed = Arc::new(Feature::parse(self, &json)?);
                self.configured
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(name.clone(), Arc::clone(&parsed));
                Ok(parsed)
            }
            Value::Object(_) => Ok(Arc::new(Feature::parse(self, v)?)),
            _ => Err(bad("feature reference")),
        }
    }

    /// A named block state provider (`worldgen/block_state_provider`).
    ///
    /// # Errors
    /// When the data is missing or malformed.
    pub fn state_provider_named(&self, name: &str) -> Result<StateProvider, DataError> {
        StateProvider::parse(self, &*self.data.read("block_state_provider", name)?)
    }

    /// Records a feature type that is not implemented.
    pub fn note_unsupported(&self, ty: &str) {
        self.unsupported
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(ty.to_owned());
    }
}

impl Library {
    /// The placed features of a biome, by step (`BiomeGenerationSettings.features()`).
    ///
    /// # Errors
    /// When the biome file is missing or malformed.
    pub fn biome_features(&self, biome: &str) -> Result<Vec<Vec<String>>, DataError> {
        let json = self.data.read("biome", biome)?;
        Ok(json["features"]
            .as_array()
            .into_iter()
            .flatten()
            .map(ids)
            .collect())
    }

    /// `BiomeGenerationSettings.hasFeature(feature)`: whether a biome lists the placed feature in
    /// any step.
    #[must_use]
    pub fn biome_has_feature(&self, biome: &str, feature: &str) -> bool {
        let mut cache = self
            .biome_sets
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if !cache.contains_key(biome) {
            let set: BTreeSet<String> = self
                .biome_features(biome)
                .unwrap_or_default()
                .into_iter()
                .flatten()
                .collect();
            cache.insert(biome.to_owned(), set);
        }
        cache[biome].contains(feature)
    }
}
