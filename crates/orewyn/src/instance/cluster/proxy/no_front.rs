//! A build without the Java protocol holds no player.

#![allow(
    clippy::unused_self,
    clippy::unused_async,
    clippy::unused_async_trait_impl,
    clippy::unnecessary_wraps,
    reason = "the signatures of `front`"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;

use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;
use uuid::Uuid;

use crate::clock::Clock;
use crate::config::{Config, ExternalFile};
use crate::instance::cluster::protocol::{GameView, PlayerCard};
use crate::instance::metrics::Metrics;
use crate::model::{EdgeLink, ListedPlayer};
use crate::net::auth::session::ProfileProperty;

pub(super) struct Front {
    pub(super) players: CancellationToken,
    pub(super) connections: TaskTracker,
}

impl Front {
    pub(super) fn prepare(_: &Config, _: &Metrics, _: &Arc<dyn Clock>) -> anyhow::Result<Self> {
        anyhow::bail!("this build runs no players: set `mode = \"game\"`")
    }

    pub(super) fn plugins(&self, _: EdgeLink) {}

    pub(super) fn online(&self) -> usize {
        0
    }

    pub(super) fn fallback(&self, _: &[String]) {}

    pub(super) fn successor(&self, _: Option<&(String, u16)>) {}

    pub(super) fn takes_players(&self, _: &str) -> bool {
        false
    }

    pub(super) fn external(
        &self,
        _: &BTreeMap<String, ExternalFile>,
        _: &Path,
    ) -> anyhow::Result<()> {
        Ok(())
    }

    pub(super) async fn listen(&self) -> anyhow::Result<(SocketAddr, JoinHandle<()>)> {
        anyhow::bail!("no Java protocol in this build")
    }

    pub(super) fn game(
        self: &Arc<Self>,
        _: &str,
        _: EdgeLink,
        _: watch::Sender<BTreeSet<String>>,
    ) -> GameEdge {
        GameEdge
    }
}

pub(super) struct GameEdge;

impl GameEdge {
    pub(super) fn drain(&self) {}

    pub(super) fn unlink(&self) {}

    pub(super) fn added(&self, _: String, _: Vec<(String, Vec<u8>)>) -> anyhow::Result<()> {
        Ok(())
    }

    pub(super) fn view(&self, _: GameView) -> anyhow::Result<()> {
        Ok(())
    }

    pub(super) fn properties(&self, _: Uuid) -> Vec<ProfileProperty> {
        Vec::new()
    }

    pub(super) fn introduce(&self, _: PlayerCard) {}

    pub(super) fn forget(&self, _: Uuid, _: u64) {}

    pub(super) fn list(&self, _: ListedPlayer) {}

    pub(super) fn unlist(&self, _: Uuid) {}
}
