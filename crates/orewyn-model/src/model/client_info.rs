//! What a client says about itself: its brand, the plugin channels it
//! registers and its settings, and what changes in play
//! ([ADR-0091](../../docs/adr/ADR-0091-client-information-and-latency.md)).

use std::fmt::Write as _;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

/// What the client sent in configuration, and the settings it sent since.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct ClientInfo {
    /// The brand from `minecraft:brand`, such as `vanilla`; empty if none.
    pub brand: String,
    /// The channels from `minecraft:register`, in the order sent. Shared by the
    /// copies, so that a change of the settings does not copy them.
    pub channels: Arc<Vec<String>>,
    /// The language, such as `en_us`.
    pub locale: String,
    /// The view distance in chunks.
    pub view_distance: u8,
    /// `full`, `system` or `hidden`.
    pub chat_mode: String,
    /// Whether chat shows colours.
    pub chat_colors: bool,
    /// The bits of the visible skin parts.
    pub skin_parts: u8,
    /// The `textures` property of the profile the player joined with, as its value, a space
    /// and its signature; empty without a signed one.
    pub skin: String,
    /// `left` or `right`.
    pub main_hand: String,
    /// Whether the client filters text.
    pub text_filtering: bool,
    /// Whether the player may be listed in the server list sample.
    pub allows_listing: bool,
    /// `all`, `decreased` or `minimal`.
    pub particles: String,
}

impl ClientInfo {
    /// The information as `key=value` lines; `channels` is space-separated.
    #[must_use]
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "brand={}", self.brand);
        let _ = writeln!(out, "channels={}", self.channels.join(" "));
        let _ = writeln!(out, "locale={}", self.locale);
        let _ = writeln!(out, "view-distance={}", self.view_distance);
        let _ = writeln!(out, "chat-mode={}", self.chat_mode);
        let _ = writeln!(out, "chat-colors={}", self.chat_colors);
        let _ = writeln!(out, "skin-parts={}", self.skin_parts);
        let _ = writeln!(out, "skin={}", self.skin);
        let _ = writeln!(out, "main-hand={}", self.main_hand);
        let _ = writeln!(out, "text-filtering={}", self.text_filtering);
        let _ = writeln!(out, "allows-listing={}", self.allows_listing);
        let _ = write!(out, "particles={}", self.particles);
        out
    }
}

/// The movement keys that a player holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[expect(clippy::struct_excessive_bools, reason = "independent keys")]
pub struct HeldKeys {
    /// Walk ahead.
    pub forward: bool,
    /// Walk back.
    pub backward: bool,
    /// Walk to the left.
    pub left: bool,
    /// Walk to the right.
    pub right: bool,
    /// Jump.
    pub jump: bool,
    /// Sneak.
    pub sneak: bool,
    /// The sprint key, which is not whether the player sprints.
    pub sprint: bool,
}

/// A change of a client in play, which the edge tells the kernel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClientChange {
    /// The round trip of the last keep-alive, in milliseconds.
    Latency(u32),
    /// The client sent its settings again.
    Info(ClientInfo),
    /// The client started or stopped flying.
    Flying(bool),
    /// The movement keys that the client holds, sent when one is pressed or released.
    Keys(HeldKeys),
    /// The client started or stopped sprinting.
    Sprinting(bool),
    /// The client started gliding with an elytra.
    Gliding,
    /// The client pressed the button that leaves the bed.
    LeftBed,
    /// The client moved the paddles of the boat that it steers.
    Paddling {
        /// The left paddle moves.
        left: bool,
        /// The right paddle moves.
        right: bool,
    },
    /// The client opened the inventory of what it rides.
    VehicleInventory,
    /// The client of a rider let go of the jump key, having charged it this far, of 100.
    RidingJump(u8),
}

/// Where the client that steers a vehicle says it is now.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Steering {
    /// The middle of the lower face of the vehicle.
    pub position: [f64; 3],
    /// Degrees.
    pub yaw: f32,
    /// Degrees.
    pub pitch: f32,
    /// Whether it stands on a block.
    pub on_ground: bool,
}

/// By the bits of the numbers, so that a change stays `Eq`.
impl PartialEq for Steering {
    fn eq(&self, other: &Self) -> bool {
        self.position.map(f64::to_bits) == other.position.map(f64::to_bits)
            && [self.yaw, self.pitch].map(f32::to_bits)
                == [other.yaw, other.pitch].map(f32::to_bits)
            && self.on_ground == other.on_ground
    }
}

impl Eq for Steering {}
