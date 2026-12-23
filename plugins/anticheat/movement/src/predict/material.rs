//! What a block does to a player who touches it, from the name of its state.
//! The numbers are those of the vanilla block list of Java 26.4.

/// What a tick on the ground leaves of the speed, for most blocks.
pub const FRICTION: f64 = 0.6;

/// A fluid in a block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fluid {
    /// Lava, not water.
    pub lava: bool,
    /// The height of its surface in the block.
    pub height: f64,
}

/// What a block does to a player.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent properties of a block"
)]
pub struct Material {
    /// What a tick on it leaves of the horizontal speed.
    pub friction: f64,
    /// What it leaves of the speed of who walks on or in it.
    pub speed: f64,
    /// What it leaves of a jump.
    pub jump: f64,
    /// What it gives back of a fall.
    pub bounce: f64,
    /// Players climb in it.
    pub climb: bool,
    /// It holds back who is in it, as a cobweb does.
    pub slows: bool,
    /// It moves players in a way that is not predicted.
    pub unknown: bool,
    /// The fluid in it.
    pub fluid: Option<Fluid>,
}

impl Material {
    /// Air, stone and most other blocks.
    pub const PLAIN: Self = Self {
        friction: FRICTION,
        speed: 1.0,
        jump: 1.0,
        bounce: 0.0,
        climb: false,
        slows: false,
        unknown: false,
        fluid: None,
    };

    /// The material of a block state, such as `minecraft:ladder[facing=north,waterlogged=false]`.
    #[must_use]
    pub fn of(state: &str) -> Self {
        let (block, properties) = state.split_once('[').unwrap_or((state, ""));
        let block = block.strip_prefix("minecraft:").unwrap_or(block);
        let plain = Self::PLAIN;
        let mut m = match block {
            "ice" | "packed_ice" | "frosted_ice" | "brittle_ice" => Self {
                friction: 0.98,
                ..plain
            },
            "blue_ice" => Self {
                friction: 0.989,
                ..plain
            },
            "slime_block" => Self {
                friction: 0.8,
                bounce: 1.0,
                ..plain
            },
            "shelf_mushroom" => Self {
                bounce: 0.75,
                ..plain
            },
            "soul_sand" => Self {
                speed: 0.4,
                ..plain
            },
            "honey_block" => Self {
                speed: 0.4,
                jump: 0.5,
                slows: true,
                ..plain
            },
            "cobweb" | "sweet_berry_bush" => Self {
                slows: true,
                ..plain
            },
            // ponytail: a move that touches one of these is accepted as it is.
            // Upgrade path: a rule and a recorded trace for each of them.
            "powder_snow" | "bubble_column" | "scaffolding" | "moving_piston" => Self {
                unknown: true,
                ..plain
            },
            "ladder"
            | "vine"
            | "weeping_vines"
            | "weeping_vines_plant"
            | "twisting_vines"
            | "twisting_vines_plant"
            | "cave_vines"
            | "cave_vines_plant" => Self {
                climb: true,
                ..plain
            },
            _ => plain,
        };
        if block.ends_with("_bed") {
            m.bounce = 0.75;
        }
        // An open trapdoor over a ladder is climbed too. Here each open one is:
        // that is what it takes to not look at the block below.
        m.climb |= block.ends_with("_trapdoor") && properties.contains("open=true");
        m.fluid = fluid(block, properties);
        m
    }
}

fn fluid(block: &str, properties: &str) -> Option<Fluid> {
    let full = 8.0 / 9.0;
    let lava = block == "lava";
    let height = match block {
        "water" | "lava" => properties
            .split(['[', ',', ']'])
            .find_map(|p| p.strip_prefix("level=")?.parse::<u8>().ok())
            .filter(|level| (1..8).contains(level))
            .map_or(full, |level| f64::from(8 - level) / 9.0),
        "kelp" | "kelp_plant" | "seagrass" | "tall_seagrass" | "bubble_column" => full,
        _ if properties.contains("waterlogged=true") => full,
        _ => return None,
    };
    Some(Fluid { lava, height })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn most_blocks_are_plain_and_special_ones_are_not() {
        assert_eq!(Material::of("minecraft:stone"), Material::PLAIN);
        assert!(Material::of("minecraft:packed_ice").friction > 0.9);
        assert!(
            Material::of("minecraft:red_bed[facing=north,occupied=false,part=foot]").bounce > 0.0
        );
        assert!(Material::of("minecraft:ladder[facing=north,waterlogged=false]").climb);
        assert!(Material::of("minecraft:oak_trapdoor[facing=north,half=top,open=true]").climb);
        assert!(!Material::of("minecraft:oak_trapdoor[facing=north,half=top,open=false]").climb);
    }

    #[test]
    fn a_fluid_is_as_high_as_its_level_says() {
        let height = |s: &str| Material::of(s).fluid.map(|f| (f.height * 9.0, f.lava));
        assert_eq!(height("minecraft:water[level=0]"), Some((8.0, false)));
        assert_eq!(height("minecraft:lava[level=6]"), Some((2.0, true)));
        assert_eq!(height("minecraft:water[level=9]"), Some((8.0, false)));
        assert_eq!(
            height("minecraft:oak_slab[type=bottom,waterlogged=true]"),
            Some((8.0, false))
        );
        assert_eq!(
            height("minecraft:oak_slab[type=bottom,waterlogged=false]"),
            None
        );
    }
}
