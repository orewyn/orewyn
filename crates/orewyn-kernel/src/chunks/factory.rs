//! What temporary worlds are made from: the templates and the generators, the save of a copy
//! as a new template, and the writer of exports.

use crate::model::world_storage::WorldStorage;
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::model::lighting::Lighting;
use orewyn_shared::world::Preset;
use orewyn_shared::world::behaviour::BlockBehaviour;
use orewyn_shared::world::physics::Physics;
use orewyn_shared::world::provider::{WorldCtx, WorldGenerator};

use super::Providers;
use super::export::Exporter;
use super::saved::{Record, SavedWorlds};
use super::settings::Settings;
use super::template::Template;
use super::world::WorldChunks;
use crate::kernel::tick::pool::Pool;
use crate::kernel::worlds::{Catalog, KeptSpawn};

/// What a plugin asked a temporary world to be made of.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CopyRequest {
    /// The template that it is a copy of.
    pub template: Option<String>,
    /// The generator of the chunks outside the template.
    pub generator: Option<String>,
    /// The seed for the generator; else the template's, else 0.
    pub seed: Option<i64>,
}

/// The templates and generators that temporary worlds are made from.
#[derive(Default)]
pub struct TemplateWorlds {
    /// The templates, by ID.
    pub templates: BTreeMap<String, Arc<Template>>,
    /// The generators that a temporary world can name, by plugin ID.
    pub generators: BTreeMap<String, Arc<dyn WorldGenerator>>,
    /// The lighting of generated chunks; `None` gives them full sky light.
    pub lighting: Option<Arc<dyn Lighting>>,
    /// How the chunks of a temporary world load; `None` when the instance has no block registry.
    pub settings: Option<Settings>,
    /// The block behaviour of the worlds that load chunks.
    pub blocks: Vec<Arc<dyn BlockBehaviour>>,
    /// The physics of temporary worlds.
    pub physics: Option<Arc<dyn Physics>>,
    /// The most chunks that a template can have.
    pub max_chunks: usize,
    /// Writes the exports of plugins; `None` refuses them.
    pub exporter: Option<Arc<dyn Exporter>>,
    /// The saved worlds of plugins; `None` when `worlds.max-saved` is 0.
    pub saved: Option<SavedWorlds>,
}

impl TemplateWorlds {
    /// The chunks of a new temporary world; `None` when the instance has no block registry.
    #[must_use]
    pub fn chunks_for(&self, world: &str, req: &CopyRequest) -> Option<WorldChunks> {
        let template = req.template.as_ref().and_then(|id| self.templates.get(id));
        let ctx = WorldCtx {
            world: world.to_owned(),
            seed: req.seed.or_else(|| template?.seed).unwrap_or(0),
            structures: true,
            dimension: self.settings.as_ref()?.dimension_type.clone(),
            preset: template.map(|t| t.preset.clone()).unwrap_or_default(),
        };
        let chunks = self.chunks(ctx, req.generator.as_deref(), None)?;
        Some(match template {
            Some(t) => chunks.copy_of(Arc::clone(t)),
            None => chunks,
        })
    }

    /// The chunks of a saved world, kept in `storage`.
    #[must_use]
    pub fn saved_chunks(
        &self,
        world: &str,
        record: &Record,
        storage: Arc<dyn WorldStorage>,
    ) -> Option<WorldChunks> {
        let ctx = WorldCtx {
            world: world.to_owned(),
            seed: record.seed,
            structures: true,
            dimension: self.settings.as_ref()?.dimension_type.clone(),
            preset: Preset::default(),
        };
        self.chunks(ctx, record.generator.as_deref(), Some(storage))
    }

    fn chunks(
        &self,
        mut ctx: WorldCtx,
        generator: Option<&str>,
        storage: Option<Arc<dyn WorldStorage>>,
    ) -> Option<WorldChunks> {
        let generator = generator.and_then(|id| self.generators.get(id));
        let settings = self.settings.clone()?;
        // A template can keep a preset that names what only a data pack has.
        if generator.is_some_and(|g| g.dimension_types(&ctx).is_err()) {
            ctx.preset = Preset::Normal;
        }
        // A stored chunk keeps its light, so what is stored is lit as the config's worlds are.
        let lit = generator.is_some() || storage.is_some();
        let providers = Providers {
            generator: generator.cloned(),
            storage,
            lighting: self.lighting.clone().filter(|_| lit),
            blocks: self.blocks.clone(),
            physics: self.physics.clone(),
            spawning: None,
            mobs: None,
        };
        Some(WorldChunks::new(ctx, providers, settings))
    }

    /// Writes the chunks of a copy to `path` as a new world of its template's storage, and adds it
    /// as the template `id`.
    // ponytail: the save is one pool job that the tick waits for, like every save of 0.1.0.
    // Upgrade path: jobs that span ticks.
    ///
    /// # Errors
    ///
    /// The world is no copy, the ID is taken, or storage fails.
    pub fn save(
        &mut self,
        pool: &Pool,
        chunks: &WorldChunks,
        (spawn, rotation): KeptSpawn,
        id: &str,
        path: &str,
    ) -> Result<(), String> {
        crate::kernel::worlds::check_template_path(path)?;
        let from = chunks
            .template()
            .ok_or("the world is not a copy of a template")?;
        if self.templates.contains_key(id) {
            return Err(format!("template `{id}` exists"));
        }
        let snapshot = chunks.snapshot()?;
        if snapshot.len() > self.max_chunks {
            return Err(format!(
                "{} chunks are over `templates.max-chunks` ({})",
                snapshot.len(),
                self.max_chunks
            ));
        }
        let storage = Arc::clone(from.storage());
        let from_dimension = from.dimension().clone();
        let seed = chunks.seed();
        let preset = chunks.preset().clone();
        let key = super::template::storage_key(id);
        let mut job = [None];
        pool.map(&mut job, |out| {
            let owned: Vec<_> = snapshot.iter().map(|c| (**c).clone()).collect();
            let written = storage
                .open(&key, path, &from_dimension)
                .and_then(|_| storage.save(&key, &owned))
                .and_then(|()| storage.world_ready(&key, seed, Some(spawn), &preset))
                .and_then(|()| storage.keep_spawn(&key, spawn, rotation));
            // Close also after a failed write.
            let closed = storage.close(&key);
            *out = Some(written.and(closed));
        });
        let [done] = job;
        done.ok_or("the save did not run")??;
        let template = Template::open(id, storage, path, &from_dimension, self.max_chunks)?;
        self.templates.insert(id.to_owned(), Arc::new(template));
        Ok(())
    }

    /// The templates and generators, for the plugin calls.
    #[must_use]
    pub fn catalog(&self) -> Catalog {
        Catalog {
            templates: self
                .templates
                .iter()
                .map(|(id, t)| {
                    let kept = t.spawn.map(|spawn| (spawn, t.spawn_rotation));
                    (id.clone(), kept)
                })
                .collect(),
            generators: self.generators.keys().cloned().collect(),
            saved: self
                .saved
                .as_ref()
                .map(SavedWorlds::ids)
                .unwrap_or_default(),
            max_saved: self.saved.as_ref().map_or(0, |s| s.max),
        }
    }
}
