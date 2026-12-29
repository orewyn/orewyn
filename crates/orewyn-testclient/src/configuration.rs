//! The client side of the configuration state.

use crate::protocol::generated::configuration::Clientbound;
use crate::protocol::generated::configuration::clientbound::ResourcePackPush;
use crate::protocol::generated::configuration::serverbound::{
    AcceptCodeOfConduct, ClientInformation, CustomPayload, FinishConfiguration, KeepAlive, Pong,
    ResourcePack, SelectKnownPacks,
};
use crate::protocol::generated::types::{
    ChatVisibility, ClientOptions, HumanoidArm, KnownPack, ParticleStatus, ResourcePackAction,
    ServerLink,
};
use crate::protocol::{BoundedString, Identifier, PrefixedVec, RestBytes, write_str};
use uuid::Uuid;

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::{ClientError, unexpected};

pub use tags::{Entries, TagsOfRegistry};

mod tags;

/// What the client saw in the configuration state.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Configured {
    /// The server's brand.
    pub brand: Option<String>,
    /// The packs the server offered.
    pub offered_packs: Vec<KnownPack>,
    /// Each registry sent, with its entry count.
    pub registries: Vec<(String, usize)>,
    /// Each registry sent, with its entries.
    pub entries: Vec<(String, Entries)>,
    /// Each registry with tags, with the entry IDs of each of its tags.
    pub tags: Vec<(String, TagsOfRegistry)>,
    /// The disconnect reason, if the server ended the connection.
    pub disconnected: Option<String>,
    /// The links of the pause menu.
    pub links: Vec<ServerLink>,
    /// The code of conduct the server asked to accept.
    pub code_of_conduct: Option<String>,
    /// The resource pack the server offered.
    pub resource_pack: Option<ResourcePackPush>,
    /// Keep-alives answered.
    pub keep_alives: usize,
}

/// What the client says about itself in configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hello {
    /// Sent on `minecraft:brand`.
    pub brand: String,
    /// The language of the client settings.
    pub locale: String,
    /// Sent on `minecraft:register` when not empty.
    pub channels: Vec<String>,
    /// Whether the player accepts the code of conduct at once.
    pub accepts_code_of_conduct: bool,
    /// What the client says about an offered resource pack, in order. With
    /// none, it stays silent until [`TestClient::answer_resource_pack`].
    pub resource_pack_answers: Vec<ResourcePackAction>,
}

impl Default for Hello {
    /// A vanilla client in American English.
    fn default() -> Self {
        Self {
            brand: "vanilla".to_owned(),
            locale: "en_us".to_owned(),
            channels: Vec::new(),
            accepts_code_of_conduct: true,
            resource_pack_answers: vec![
                ResourcePackAction::Accepted,
                ResourcePackAction::Downloaded,
                ResourcePackAction::SuccessfullyLoaded,
            ],
        }
    }
}

impl TestClient {
    /// Runs configuration as a vanilla client does: sends its settings and
    /// brand, answers known packs with `answer_packs` (or the offered packs
    /// when `None`), and finishes.
    ///
    /// A player who does not accept the code of conduct never finishes:
    /// call [`TestClient::accept_code_of_conduct`] after a timeout.
    ///
    /// # Errors
    ///
    /// Fails on a timeout, a closed connection or a bad packet.
    pub async fn configure(
        &mut self,
        answer_packs: Option<Vec<KnownPack>>,
    ) -> Result<Configured, ClientError> {
        self.send_hello().await?;
        let mut seen = Configured::default();
        self.read_configuration(answer_packs, &mut seen).await?;
        Ok(seen)
    }

    /// Accepts the code of conduct.
    ///
    /// # Errors
    ///
    /// Fails if the connection fails.
    pub async fn accept_code_of_conduct(&mut self) -> Result<(), ClientError> {
        self.send_packet(&AcceptCodeOfConduct).await
    }

    /// Says what happened to the resource pack `id`.
    ///
    /// # Errors
    ///
    /// Fails if the connection fails.
    pub async fn answer_resource_pack(
        &mut self,
        id: Uuid,
        action: ResourcePackAction,
    ) -> Result<(), ClientError> {
        self.send_packet(&ResourcePack { id, action }).await
    }

    /// Reads configuration packets into `seen` until play or a disconnect.
    ///
    /// # Errors
    ///
    /// Fails on a timeout, a closed connection or a bad packet.
    pub async fn read_configuration(
        &mut self,
        answer_packs: Option<Vec<KnownPack>>,
        seen: &mut Configured,
    ) -> Result<(), ClientError> {
        loop {
            match self
                .recv_packet("a configuration packet", Clientbound::decode)
                .await?
            {
                Clientbound::CustomPayload(p) if p.channel.as_str() == "minecraft:brand" => {
                    let mut data: &[u8] = &p.data;
                    seen.brand = crate::protocol::read_str(&mut data, 32767).ok();
                }
                Clientbound::SelectKnownPacks(p) => {
                    seen.offered_packs = p.packs.to_vec();
                    let packs = answer_packs.clone().unwrap_or_else(|| p.packs.to_vec());
                    self.send_packet(&SelectKnownPacks {
                        packs: PrefixedVec::new(packs).map_err(unexpected)?,
                    })
                    .await?;
                }
                Clientbound::RegistryData(r) => {
                    if r.registry.to_string() == "minecraft:dimension_type" {
                        self.view.dimension_types =
                            r.entries.iter().map(|e| e.id.to_string()).collect();
                    }
                    if r.registry.to_string() == "minecraft:chat_type" {
                        let mut ids = r.entries.iter().map(|e| e.id.to_string());
                        self.chat.chat_type = ids.position(|id| id == "minecraft:chat");
                    }
                    seen.registries
                        .push((r.registry.to_string(), r.entries.len()));
                    let entries = r.entries.iter();
                    let entries = entries.map(|e| (e.id.to_string(), e.data.clone()));
                    seen.entries
                        .push((r.registry.to_string(), entries.collect()));
                }
                Clientbound::UpdateTags(t) => seen.tags = tags::read(&t),
                Clientbound::ServerLinks(l) => seen.links = l.links.to_vec(),
                Clientbound::CodeOfConduct(c) => {
                    seen.code_of_conduct = Some(c.text.as_str().to_owned());
                    if self.hello.accepts_code_of_conduct {
                        self.accept_code_of_conduct().await?;
                    }
                }
                Clientbound::ResourcePackPush(p) => {
                    for action in self.hello.resource_pack_answers.clone() {
                        self.answer_resource_pack(p.id, action).await?;
                    }
                    seen.resource_pack = Some(p);
                }
                Clientbound::KeepAlive(k) => {
                    seen.keep_alives += 1;
                    self.send_packet(&KeepAlive { id: k.id }).await?;
                }
                Clientbound::Ping(p) => self.send_packet(&Pong { id: p.id }).await?,
                Clientbound::Disconnect(d) => {
                    seen.disconnected = Some(d.reason.plain_text().unwrap_or("?").to_owned());
                    return Ok(());
                }
                Clientbound::FinishConfiguration(_) => {
                    self.send_packet(&FinishConfiguration).await?;
                    self.state = crate::protocol::State::Play;
                    return Ok(());
                }
                _ => {}
            }
        }
    }
}

impl TestClient {
    /// Changes the view distance in the client's settings, as its options screen does.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn set_view_distance(&mut self, chunks: i8) -> Result<(), ClientError> {
        let mut information = options(&self.hello.locale);
        information.view_distance = chunks;
        // The packets of configuration and play share the shape of these settings.
        let packet =
            crate::protocol::generated::play::serverbound::ClientInformation { information };
        self.send_packet(&packet).await
    }

    async fn send_hello(&mut self) -> Result<(), ClientError> {
        let hello = self.hello.clone();
        self.send_packet(&ClientInformation {
            information: options(&hello.locale),
        })
        .await?;
        let mut brand = Vec::new();
        write_str(&mut brand, &hello.brand);
        self.send_packet(&CustomPayload {
            channel: Identifier::minecraft("brand").map_err(unexpected)?,
            data: RestBytes::new(brand).map_err(unexpected)?,
        })
        .await?;
        if !hello.channels.is_empty() {
            self.send_packet(&CustomPayload {
                channel: Identifier::minecraft("register").map_err(unexpected)?,
                data: RestBytes::new(hello.channels.join("\0").into_bytes()).map_err(unexpected)?,
            })
            .await?;
        }
        Ok(())
    }
}

fn options(locale: &str) -> ClientOptions {
    ClientOptions {
        language: BoundedString::truncated(locale),
        view_distance: 10,
        chat_visibility: ChatVisibility::Full,
        chat_colors: true,
        model_customisation: 0x7f,
        main_hand: HumanoidArm::Right,
        text_filtering: false,
        allows_listing: true,
        particle_status: ParticleStatus::All,
    }
}
