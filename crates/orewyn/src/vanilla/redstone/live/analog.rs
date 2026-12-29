//! The comparator signals that a block state gives by itself. Containers answer through the level,
//! which reads their contents.

use orewyn_shared::world::BlockRegistry;

/// The signal of a state, or none.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Analog(Option<u8>);

impl Analog {
    pub(super) fn of(registry: &BlockRegistry, state: u32) -> Self {
        let Some(name) = registry.block_name(state) else {
            return Self::default();
        };
        let Some(info) = registry.state(state) else {
            return Self::default();
        };
        let number = |key: &str| {
            info.pairs()
                .find(|(k, _)| *k == key)
                .and_then(|(_, v)| v.parse::<u8>().ok())
                .unwrap_or(0)
        };
        let signal = match name.strip_prefix("minecraft:").unwrap_or(name) {
            // A detector rail reads 0 unless the level finds a cart with slots on it.
            // A command block reads 0 unless the level knows that its command succeeded.
            "cauldron"
            | "detector_rail"
            | "command_block"
            | "chain_command_block"
            | "repeating_command_block" => 0,
            "composter" | "water_cauldron" | "powder_snow_cauldron" => number("level"),
            "lava_cauldron" => 3,
            "cake" => 7_u8.saturating_sub(number("bites")).saturating_mul(2),
            "end_portal_frame" => {
                let eye = info.pairs().any(|(k, v)| k == "eye" && v == "true");
                u8::from(eye) * 15
            }
            "beehive" | "bee_nest" => number("honey_level"),
            n if n.ends_with("copper_golem_statue") => {
                let pose = info.pairs().find(|(k, _)| *k == "copper_golem_pose");
                match pose.map(|p| p.1) {
                    Some("sitting") => 2,
                    Some("running") => 3,
                    Some("star") => 4,
                    _ => 1,
                }
            }
            "respawn_anchor" => number("charges").saturating_mul(15) / 4,
            n if n.ends_with("_candle_cake") || n == "candle_cake" => 14,
            n if n.ends_with("copper_bulb") => {
                let lit = info.pairs().any(|(k, v)| k == "lit" && v == "true");
                u8::from(lit) * 15
            }
            _ => return Self::default(),
        };
        Self(Some(signal))
    }

    pub(super) fn signal(self) -> Option<u8> {
        self.0
    }

    pub(super) fn has(self) -> bool {
        self.0.is_some()
    }
}
