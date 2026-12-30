//! The kernel's side of `host:storage/write`.

use std::sync::Arc;

use orewyn_shared::world::ChunkPos;

use crate::kernel::chunks::{ExportJob, Exporter};
use crate::kernel::tick::State;
use crate::kernel::tick::pool::spawn_thread;
use crate::kernel::worlds::ExportRequest;

impl State {
    pub(crate) fn save_world(&mut self, world: &str) {
        // A save that a plugin asks for is not left for later.
        self.finish_backup();
        self.finish_loads(world);
        self.settle_entities(world);
        if let Some(chunks) = self.chunks.get_mut(world) {
            chunks.flush(&self.pool);
        }
    }

    pub(crate) fn load_stored(&mut self, world: &str, at: &[ChunkPos]) {
        if let Some(chunks) = self.chunks.get_mut(world) {
            chunks.load_stored(at);
        }
    }

    /// Takes the chunks of an export and writes them on a thread of their own.
    pub(crate) fn export_world(&mut self, world: &str, request: ExportRequest) {
        let path = request.path.clone();
        // The export holds what was written before it was asked for, so it cannot wait.
        self.finish_loads(world);
        self.settle_entities(world);
        let started = self.export_job(world, request).and_then(|(exporter, job)| {
            let worlds = Arc::clone(&self.worlds);
            // ponytail: a stop of the instance ends a running export. Upgrade path: join the
            // thread at shutdown.
            spawn_thread("orewyn-export", move || {
                worlds.finish_export(&job.path, exporter.export(&job));
            })
            .map_err(|e| format!("the export thread did not start: {e}"))
        });
        if let Err(why) = started {
            self.worlds.finish_export(&path, Err(why));
        }
    }

    fn export_job(
        &self,
        world: &str,
        request: ExportRequest,
    ) -> Result<(Arc<dyn Exporter>, ExportJob), String> {
        let exporter = self
            .templates
            .exporter
            .clone()
            .ok_or("this instance cannot export worlds")?;
        let chunks = self
            .chunks
            .get(world)
            .ok_or_else(|| format!("`{world}` has no chunks"))?;
        let row = self.worlds.row(world);
        let spawn_rotation = row.as_ref().map_or([0.0; 2], |r| r.rotation);
        let spawn = row.map_or((0.5, 64.0, 0.5), |r| r.spawn);
        #[allow(clippy::cast_possible_truncation, reason = "a spawn point is in range")]
        let block = |v: f64| v.floor() as i32;
        let job = ExportJob {
            source: chunks.export_source(request.region)?,
            format: request.format,
            path: request.path,
            region: request.region,
            dimension: chunks.storage_dimension(),
            seed: chunks.seed(),
            preset: chunks.preset().clone(),
            spawn: (block(spawn.0), block(spawn.1), block(spawn.2)),
            spawn_rotation,
        };
        Ok((exporter, job))
    }
}
