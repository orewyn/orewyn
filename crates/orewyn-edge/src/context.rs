//! What every connection shares.

use std::sync::Arc;
use std::time::Duration;

use crate::model::{EdgeLink, WorldSet};
use crate::net::auth::session::{ServiceKeys, SessionService};
use crate::protocol::Uuid;
use tokio_util::sync::CancellationToken;

use crate::edge::components::ComponentCodec;
use crate::edge::error::EdgeError;
use crate::edge::forwarding::ForwardingSecret;
use crate::edge::frame_cache::FrameCache;
use crate::edge::registries::SyncPackets;
use crate::edge::shared::Shared;
use crate::model::RegistrySync;

/// The edge's settings, mapped from the config by the instance.
#[derive(Debug, Clone)]
pub struct EdgeSettings {
    /// The server list icon as PNG bytes, 64 x 64.
    pub favicon: Option<Vec<u8>>,
    /// How long the edge waits for each packet before play.
    pub handshake_timeout: Duration,
    /// How long a client has in total to reach play after it connects.
    pub pre_play_timeout: Duration,
    /// The logins a minute that one address may start.
    pub max_logins_per_address_per_minute: u32,
    /// The packets a second that a client in play may send on average.
    pub max_packets_per_second: u32,
    /// Compress packets of at least this many bytes; `None` for no compression.
    pub compression: Option<u32>,
    /// The links of the pause menu, as label and URL.
    pub server_links: Vec<(String, String)>,
    /// What a player accepts before play, if anything.
    pub code_of_conduct: Option<crate::edge::CodeOfConduct>,
    /// The resource pack a player is offered before play, if any.
    pub resource_pack: Option<crate::edge::ResourcePack>,
    /// The persistent worlds and the world that players join.
    pub worlds: WorldSet,
    /// The dimension type of each world by world ID. A world that is not listed is an overworld.
    pub dimension_types: std::collections::BTreeMap<String, String>,
    /// Time between keep-alives in play.
    pub keep_alive_interval: Duration,
    /// How long a client has to answer a keep-alive.
    pub keep_alive_timeout: Duration,
    /// The view distance of the game instance, on a proxy; else the live
    /// setting of `access` holds.
    pub view_distance: Option<u32>,
    /// The simulation distance of the game instance, on a proxy; else the live
    /// setting of `access` holds.
    pub simulation_distance: Option<u32>,
    /// The block states, for the block counts of chunk sections. Without it only state 0 is air.
    pub blocks: Option<Arc<orewyn_shared::world::BlockRegistry>>,
    /// The operators, bans and whitelist.
    pub access: Arc<crate::model::access::Access>,
    /// Spawn points that `setworldspawn` moved.
    pub spawns: crate::model::Spawns,
    /// The ID of `minecraft:player` in the entity type registry.
    pub player_type: i32,
    /// The registry IDs of the statistics.
    pub statistics: Arc<crate::model::statistics::StatIds>,
    /// How chat signatures are relayed; `None` sends every line as a system
    /// message ([ADR-2622](../../../docs/adr/ADR-2622-signed-chat-is-relayed.md)).
    pub chat: Option<ChatSigning>,
}

/// The checks of signed chat.
#[derive(Debug, Clone)]
pub struct ChatSigning {
    /// Whether a player without a valid session cannot chat.
    pub require: bool,
    /// The keys that Mojang signs session keys with.
    pub keys: ServiceKeys,
}

/// How players are checked.
#[derive(Clone)]
pub enum Auth {
    /// Key exchange, encryption and the session check.
    Online(Arc<SessionService>),
    /// A Velocity proxy checks players and forwards who they are; a login
    /// without its signed answer is refused.
    Forwarded(ForwardingSecret),
    /// No check: offline IDs and no encryption. For development only.
    Offline,
}

impl std::fmt::Debug for Auth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Online(_) => "Online",
            Self::Forwarded(_) => "Forwarded",
            Self::Offline => "Offline",
        })
    }
}

/// State shared by all connections of an instance.
#[derive(Debug)]
pub struct EdgeContext {
    /// The settings.
    pub settings: EdgeSettings,
    /// How players are checked.
    pub auth: Auth,
    /// The channels to the kernel.
    pub link: EdgeLink,
    /// This instance's session ID, sent at the end of login.
    pub session_id: Uuid,
    /// The registry and tag packets of the configuration state.
    pub(crate) sync: SyncPackets,
    /// The framed chunk packets that clients share.
    pub(crate) frames: FrameCache,
    pub(crate) updates: FrameCache<crate::model::EntityUpdate>,
    /// The players in play, for the others that see them.
    pub roster: crate::edge::roster::Roster,
    /// What the edges of one proxy have in common.
    pub(crate) shared: Arc<Shared>,
    /// On a proxy, the name of the game instance that this edge is of.
    pub(crate) game: Option<String>,
    /// The ID of `minecraft:chat` in the chat type registry.
    pub(crate) chat_type: i32,
    /// Item components between their stored and packet forms.
    pub(crate) components: ComponentCodec,
    /// Cancelled when the instance shuts down.
    pub shutdown: CancellationToken,
}

impl EdgeContext {
    /// A context with no players online.
    ///
    /// # Errors
    ///
    /// Fails if the registry data has a name that is not an identifier.
    pub fn new(
        settings: EdgeSettings,
        auth: Auth,
        link: EdgeLink,
        session_id: Uuid,
        registries: &RegistrySync,
        shutdown: CancellationToken,
    ) -> Result<Self, EdgeError> {
        Ok(Self {
            sync: SyncPackets::build(
                registries,
                settings
                    .compression
                    .map(|t| usize::try_from(t).unwrap_or(usize::MAX)),
            )?,
            components: ComponentCodec::new(registries),
            chat_type: chat_type(registries),
            shared: Arc::new(Shared::new(settings.max_logins_per_address_per_minute)),
            game: None,
            settings,
            auth,
            link,
            session_id,
            frames: FrameCache::default(),
            updates: FrameCache::default(),
            roster: crate::edge::roster::Roster::default(),
            shutdown,
        })
    }

    /// Whether a player without a chat session is refused, which the join
    /// packet and the server list say. As in vanilla, only while Mojang's
    /// keys are there to check a session with.
    pub(crate) fn enforces_secure_chat(&self) -> bool {
        self.session_keys().is_some_and(|keys| !keys.is_empty())
            && self.settings.chat.as_ref().is_some_and(|c| c.require)
    }

    /// The keys to check a chat session with: none where players are not
    /// checked or chat is not signed.
    pub(crate) fn session_keys(&self) -> Option<Arc<[Vec<u8>]>> {
        let checked = !matches!(self.auth, Auth::Offline);
        let chat = self.settings.chat.as_ref().filter(|_| checked)?;
        Some(chat.keys.current())
    }

    /// The chunks around a player that the client sees.
    #[must_use]
    pub fn view_distance(&self) -> u32 {
        let of_game = self.settings.view_distance;
        of_game.unwrap_or_else(|| self.settings.access.live().view_distance())
    }

    /// The chunks around a player that the client simulates.
    #[must_use]
    pub fn simulation_distance(&self) -> u32 {
        let of_game = self.settings.simulation_distance;
        of_game.unwrap_or_else(|| self.settings.access.live().simulation_distance())
    }

    /// Makes this edge one of a proxy's: it counts its players, numbers them
    /// and finds the other game instances in `shared`.
    #[must_use]
    pub fn sharing(mut self, shared: Arc<Shared>, game: String) -> Self {
        self.shared = shared;
        self.game = Some(game);
        self
    }

    /// Players in the play state now.
    #[must_use]
    pub fn online(&self) -> u32 {
        self.shared.online()
    }

    /// The players that the server list ping and Query count: those in play but the
    /// vanished.
    pub fn counted(&self) -> u32 {
        let games = self.shared.all_games();
        let vanished = if games.is_empty() {
            self.roster.vanished()
        } else {
            games.iter().map(|game| game.roster.vanished()).sum()
        };
        self.online().saturating_sub(vanished)
    }

    /// The players of this edge and, on a proxy, of its game instances, as a
    /// server list may name them.
    pub(crate) fn listed_players(&self) -> Vec<(Uuid, String)> {
        // A proxy answers a ping with the edge of a game instance, which is one of them.
        let games = self.shared.all_games();
        if games.is_empty() {
            return self.roster.listed();
        }
        games.iter().flat_map(|game| game.roster.listed()).collect()
    }

    /// The names of the players in play but the vanished, sorted.
    #[must_use]
    pub fn player_names(&self) -> Vec<String> {
        self.roster.names()
    }

    /// The name of the world that players join, when one is configured.
    #[must_use]
    pub fn default_world_name(&self) -> Option<String> {
        let world = self.settings.worlds.default_world()?;
        Some(world.id.clone())
    }
}

/// The ID of the vanilla chat type, which a data pack can change.
fn chat_type(registries: &RegistrySync) -> i32 {
    let entries = registries
        .registries
        .iter()
        .find(|(name, _)| name == "minecraft:chat_type");
    let at = entries.and_then(|(_, names)| names.iter().position(|n| n == "minecraft:chat"));
    at.and_then(|at| i32::try_from(at).ok()).unwrap_or(0)
}
