//! Applies the changed keys of the config file while the instance runs
//! ([ADR-3751](../../../../docs/adr/ADR-3751-changed-config-keys-apply-while-running.md)).
//! What a key sets is changed only when the key changes in the file, so a value that the
//! management protocol or a plugin set stays until then. The plugins reload by themselves.

use std::path::PathBuf;

use tokio_util::sync::CancellationToken;

use crate::clock;
use crate::config::{Config, ReloadSettings, ServerProperties};
use crate::model::EdgeLink;

mod apply;

/// The config file and what of it the instance runs.
pub(crate) struct ConfigWatch {
    path: PathBuf,
    properties: Option<ServerProperties>,
    timing: ReloadSettings,
    /// Whether this is a game instance, whose proxy holds the server list and the views.
    game: bool,
    text: String,
    config: Config,
}

impl ConfigWatch {
    /// Reads the file as the start has it, before the worlds load, which takes long enough
    /// for an edit. `None` without a file, with `plugin-reload.enabled = false`, or when the
    /// file no longer reads. Boxed, so that it does not grow the future of the start.
    pub(crate) fn prepare(start: &Config) -> Option<Box<Self>> {
        let path = start.source.clone().filter(|_| start.reload.enabled)?;
        let text = std::fs::read_to_string(&path).ok()?;
        let properties = start.server_properties.clone();
        let config = Config::from_toml_over(&text, properties.as_ref()).ok()?;
        Some(Box::new(Self {
            path,
            properties,
            timing: start.reload,
            game: matches!(start.cluster, crate::config::Cluster::Game { .. }),
            text,
            config,
        }))
    }

    /// Looks at the file once per `poll-ms` until `stop` is cancelled. A change applies
    /// once the file has stayed the same for `debounce-ms`.
    pub(crate) async fn run(mut self, link: EdgeLink, stop: CancellationToken) {
        // The last text that was looked at, applied or refused.
        let mut seen = self.text.clone();
        while !stop.is_cancelled() {
            let look = Box::pin(self.look(&link, &mut seen));
            stop.run_until_cancelled(look).await;
        }
    }

    /// Waits for the next look, and applies the file when it differs from `seen`.
    async fn look(&mut self, link: &EdgeLink, seen: &mut String) {
        clock::sleep(self.timing.poll).await;
        let Some(mut text) = self.read().await.filter(|t| t != seen) else {
            return;
        };
        loop {
            clock::sleep(self.timing.debounce).await;
            match self.read().await {
                Some(now) if now != text => text = now,
                _ => break,
            }
        }
        seen.clone_from(&text);
        self.apply(link, text).await;
    }

    /// `None` while the file cannot be read, as between the two steps of some editors.
    async fn read(&self) -> Option<String> {
        tokio::fs::read_to_string(&self.path).await.ok()
    }
}
