//! The client side of the configuration state.

use orewyn_protocol::generated::configuration::Clientbound;
use orewyn_protocol::generated::configuration::serverbound::{
    ClientInformation, CustomPayload, FinishConfiguration, KeepAlive, Pong, SelectKnownPacks,
};
use orewyn_protocol::generated::types::{
    ChatVisibility, ClientOptions, HumanoidArm, KnownPack, ParticleStatus,
};
use orewyn_protocol::{BoundedString, Identifier, PrefixedVec, RestBytes, write_str};

use crate::client::TestClient;
use crate::error::ClientError;

/// What the client saw in the configuration state.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Configured {
    /// The server's brand.
    pub brand: Option<String>,
    /// The packs the server offered.
    pub offered_packs: Vec<KnownPack>,
    /// Each registry sent, with its entry count.
    pub registries: Vec<(String, usize)>,
    /// How many registries had tags.
    pub tag_registries: usize,
    /// The disconnect reason, if the server ended the connection.
    pub disconnected: Option<String>,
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
}

impl Default for Hello {
    /// A vanilla client in American English.
    fn default() -> Self {
        Self {
            brand: "vanilla".to_owned(),
            locale: "en_us".to_owned(),
            channels: Vec::new(),
        }
    }
}

impl TestClient {
    /// Runs configuration as a vanilla client does: sends its settings and
    /// brand, answers known packs with `answer_packs` (or the offered packs
    /// when `None`), and finishes.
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
        loop {
            match self
                .recv_packet("a configuration packet", Clientbound::decode)
                .await?
            {
                Clientbound::CustomPayload(p) if p.channel.as_str() == "minecraft:brand" => {
                    let mut data: &[u8] = &p.data;
                    seen.brand = orewyn_protocol::read_str(&mut data, 32767).ok();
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
                    seen.registries
                        .push((r.registry.to_string(), r.entries.len()));
                }
                Clientbound::UpdateTags(t) => seen.tag_registries = t.registries.len(),
                Clientbound::KeepAlive(k) => self.send_packet(&KeepAlive { id: k.id }).await?,
                Clientbound::Ping(p) => self.send_packet(&Pong { id: p.id }).await?,
                Clientbound::Disconnect(d) => {
                    seen.disconnected = Some(d.reason.plain_text().unwrap_or("?").to_owned());
                    return Ok(seen);
                }
                Clientbound::FinishConfiguration(_) => {
                    self.send_packet(&FinishConfiguration).await?;
                    self.state = orewyn_protocol::State::Play;
                    return Ok(seen);
                }
                _ => {}
            }
        }
    }
}

impl TestClient {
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

fn unexpected(e: impl std::fmt::Display) -> ClientError {
    ClientError::Unexpected(e.to_string())
}
