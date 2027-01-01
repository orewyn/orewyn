//! What the host services that answer later work with. The default does nothing: a request
//! gets its ticket and no answer, which is what a replay needs, because the recording holds
//! the replies.

use crate::kernel::PluginFolder;

use crate::plugin::host::db::PluginDb;
use crate::plugin::host::host_cluster::ClusterCalls;
use crate::plugin::host::host_data_packs::PackFiles;
use crate::plugin::host::host_fetch::PluginFetch;
use crate::plugin::host::host_pack_manage::{PackReload, Reloading};
use crate::plugin::host::host_profiles::PluginProfiles;
use crate::plugin::host::host_vanilla::VanillaFiles;
use crate::plugin::host::jobs::JobPool;
use crate::plugin::host::locate::Locator;
use crate::plugin::host::render::Renderer;
use crate::plugin::host::telemetry::PluginTelemetry;

/// The database, the structure search, the renderer and the other services of an instance.
#[derive(Default)]
pub struct HostServices {
    /// The commit that the instance was built from, for a package of another build.
    pub commit: &'static str,
    /// `host:instance`: players join without an account.
    pub offline_mode: bool,
    /// `host:instance`: `cluster.name`, empty when unset.
    pub instance_name: String,
    /// `host:instance/operate`: the instance is a game instance of a cluster.
    pub game_instance: bool,
    /// `host:database`.
    pub database: PluginDb,
    /// `host:structures`.
    pub structures: Locator,
    /// `host:vanilla-data`.
    pub vanilla: std::sync::Arc<VanillaFiles>,
    /// `host:data-packs`.
    pub data_packs: std::sync::Arc<PackFiles>,
    /// `host:data-packs/manage`.
    pub reload: std::sync::Arc<Reloading>,
    /// `host:structures/saved`.
    pub saved_structures: Option<std::sync::Arc<dyn crate::model::GameTests>>,
    /// `host:images`.
    pub images: Renderer,
    /// `host:jobs`.
    pub jobs: JobPool,
    /// `host:cluster`.
    pub cluster: ClusterCalls,
    /// `host:profiles`.
    pub profiles: PluginProfiles,
    /// `host:http/send`.
    pub fetch: PluginFetch,
    /// `host:telemetry`.
    pub telemetry: std::sync::Arc<PluginTelemetry>,
    /// Told each setting of each plugin folder as it is read, so that the
    /// instance can keep a secret out of its logs.
    pub setting_read: Option<fn(key: &str, value: &str)>,
}

impl HostServices {
    /// Takes what reads the data packs again, once the instance has read them.
    pub fn pack_reload(&self, reload: std::sync::Arc<dyn PackReload>) {
        self.reload.set(reload);
    }

    /// For a replay: the services that answer later stay off, the config's facts do not.
    #[must_use]
    pub fn unanswered(
        config: &crate::config::Config,
        packs: std::sync::Arc<orewyn_datapack::Packs>,
        saved_structures: Option<std::sync::Arc<dyn crate::model::GameTests>>,
        commit: &'static str,
    ) -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            commit,
            offline_mode: config.offline_mode(),
            instance_name: config.instance_name.clone(),
            game_instance: matches!(config.cluster, crate::config::Cluster::Game { .. }),
            vanilla: VanillaFiles::new(&config.data_dir),
            data_packs: PackFiles::new(packs),
            saved_structures,
            ..Self::default()
        })
    }

    /// Tells `setting_read` each setting of `folders`.
    pub fn settings_read<'a>(&self, folders: impl Iterator<Item = &'a PluginFolder>) {
        let Some(tell) = self.setting_read else {
            return;
        };
        for folder in folders {
            for (key, value) in &folder.values {
                tell(key, value);
            }
            // Secrets in nested tables too.
            let trees = crate::config::SETTINGS_FILES.iter().filter_map(|name| {
                let text = std::str::from_utf8(folder.files.get(*name)?).ok()?;
                crate::config::plugin_tree(name, text).ok()
            });
            for tree in trees {
                tree.strings("", &mut |key, value| tell(key, value));
            }
        }
    }
}
