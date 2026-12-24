//! Decoding the whole registry once, and writing properties back.

use orewyn_shared::world::{BlockRegistry, StateInfo};

use super::{BlockId, Face, Info, Kind, Prop, Props, Side};
use crate::vanilla::redstone::Direction;
use crate::vanilla::redstone::rail::RailShape;

/// Every state of a registry, decoded.
#[derive(Debug, Clone)]
pub(crate) struct Table {
    kinds: Vec<Kind>,
    infos: Vec<Info>,
    props: Vec<Props>,
}

impl Table {
    pub(crate) fn new(registry: &BlockRegistry) -> Self {
        let names = registry.block_names();
        let kinds: Vec<Kind> = names.iter().map(|n| kind_of(n)).collect();
        let mut by_block = vec![Vec::new(); names.len()];
        let mut infos = Vec::with_capacity(registry.state_count());
        let count = u32::try_from(registry.state_count()).unwrap_or(u32::MAX);
        for id in 0..count {
            let Some(state) = registry.state(id) else {
                break;
            };
            let block = state.block as usize;
            let kind = kinds.get(block).copied().unwrap_or(Kind::Other);
            if let Some(list) = by_block.get_mut(block) {
                list.push(id);
            }
            infos.push(decode(kind, BlockId(state.block), state));
        }
        let props = by_block
            .iter()
            .zip(&kinds)
            .map(|(states, kind)| match kind {
                Kind::Other => Props::default(),
                _ => Props::of(registry, states),
            })
            .collect();
        Self {
            kinds,
            infos,
            props,
        }
    }

    /// The decoded state. An unknown ID is air-like.
    pub(crate) fn info(&self, id: u32) -> Info {
        self.infos
            .get(id as usize)
            .copied()
            .unwrap_or_else(|| blank(Kind::Other, BlockId(0)))
    }

    /// The kind of a block.
    pub(crate) fn kind_of(&self, block: BlockId) -> Kind {
        let kind = self.kinds.get(block.0 as usize);
        kind.copied().unwrap_or(Kind::Other)
    }

    /// `id` with the shape of a rail set.
    pub(crate) fn with_shape(&self, id: u32, shape: RailShape) -> u32 {
        self.with(id, self.info(id).shape as u8, Prop::Shape, shape as u8)
    }

    fn with(&self, id: u32, current: u8, prop: Prop, value: u8) -> u32 {
        let block = self.info(id).block.0 as usize;
        self.props
            .get(block)
            .map_or(id, |p| p.with(id, current, prop, value))
    }

    /// `id` with a boolean property set.
    pub(crate) fn with_bool(&self, id: u32, prop: Prop, value: bool) -> u32 {
        let i = self.info(id);
        let now = match prop {
            Prop::Powered => i.powered,
            Prop::Enabled => i.enabled,
            Prop::Lit => i.lit,
            Prop::Open => i.open,
            Prop::Extended => i.extended,
            Prop::Short => i.short,
            Prop::Attached => i.attached,
            Prop::Disarmed => i.disarmed,
            _ => i.locked,
        };
        self.with(id, u8::from(now), prop, u8::from(value))
    }

    /// `id` with the power level set.
    pub(crate) fn with_power(&self, id: u32, power: u8) -> u32 {
        self.with(id, self.info(id).power, Prop::Power, power)
    }

    /// `id` with a wire side set.
    pub(crate) fn with_side(&self, id: u32, dir: Direction, side: Side) -> u32 {
        let prop = match dir {
            Direction::North => Prop::North,
            Direction::East => Prop::East,
            Direction::South => Prop::South,
            Direction::West => Prop::West,
            Direction::Down | Direction::Up => return id,
        };
        self.with(id, self.info(id).side(dir) as u8, prop, side as u8)
    }

    /// `id` with the type of a sticky or a plain piston.
    pub(crate) fn with_sticky(&self, id: u32, sticky: bool) -> u32 {
        let now = u8::from(self.info(id).sticky);
        self.with(id, now, Prop::Type, u8::from(sticky))
    }

    /// `id` turned to face `dir`.
    pub(crate) fn with_facing(&self, id: u32, dir: Direction) -> u32 {
        self.with(id, self.info(id).facing as u8, Prop::Facing, dir as u8)
    }

    /// `id` with the comparator mode switched.
    pub(crate) fn toggle_mode(&self, id: u32) -> u32 {
        let now = self.info(id).subtract;
        self.with(id, u8::from(now), Prop::Mode, u8::from(!now))
    }

    /// `id` with the next repeater delay.
    pub(crate) fn cycle_delay(&self, id: u32) -> u32 {
        let now = self.info(id).delay;
        self.with(id, now, Prop::Delay, now % 4 + 1)
    }

    /// `id` as the other or the same half of a door.
    pub(crate) fn with_upper(&self, id: u32, upper: bool) -> u32 {
        let now = u8::from(self.info(id).upper);
        self.with(id, now, Prop::Half, u8::from(upper))
    }
}

fn blank(kind: Kind, block: BlockId) -> Info {
    Info {
        kind,
        block,
        facing: Direction::North,
        face: Face::default(),
        upper: false,
        power: 0,
        delay: 1,
        powered: false,
        enabled: false,
        lit: false,
        open: false,
        locked: false,
        subtract: false,
        extended: false,
        sticky: false,
        short: false,
        attached: false,
        disarmed: false,
        shape: RailShape::default(),
        sides: [Side::None; 4],
    }
}

fn decode(kind: Kind, block: BlockId, state: &StateInfo) -> Info {
    let mut i = blank(kind, block);
    if kind == Kind::Other {
        return i;
    }
    for (name, value) in state.pairs() {
        let on = value == "true";
        match name {
            "facing" => i.facing = Direction::from_name(value).unwrap_or_default(),
            "face" if value == "floor" => i.face = Face::Floor,
            "face" if value == "ceiling" => i.face = Face::Ceiling,
            "half" => i.upper = value == "upper",
            "power" => i.power = value.parse().unwrap_or(0),
            "delay" => i.delay = value.parse().unwrap_or(1),
            "powered" => i.powered = on,
            "enabled" => i.enabled = on,
            "lit" => i.lit = on,
            "open" => i.open = on,
            "locked" => i.locked = on,
            "attached" => i.attached = on,
            "disarmed" => i.disarmed = on,
            "mode" => i.subtract = value == "subtract",
            "shape" => i.shape = RailShape::from_name(value).unwrap_or_default(),
            "extended" => i.extended = on,
            "type" => i.sticky = value == "sticky",
            "short" => i.short = on,
            side => {
                let dir = Direction::HORIZONTAL.iter().position(|d| d.name() == side);
                if let Some(slot) = dir.and_then(|d| i.sides.get_mut(d)) {
                    *slot = match value {
                        "up" => Side::Up,
                        "side" | "true" => Side::Flat,
                        _ => Side::None,
                    };
                }
            }
        }
    }
    i
}

/// The kind of a block, by its name.
fn kind_of(name: &str) -> Kind {
    let Some(n) = name.strip_prefix("minecraft:") else {
        return Kind::Other;
    };
    let stone = matches!(
        n,
        "stone_button"
            | "polished_blackstone_button"
            | "stone_pressure_plate"
            | "polished_blackstone_pressure_plate"
    );
    let by_hand = !n.starts_with("iron_");
    match n {
        "redstone_wire" => Kind::Wire,
        "redstone_torch" => Kind::Torch,
        "redstone_wall_torch" => Kind::WallTorch,
        "redstone_block" => Kind::RedstoneBlock,
        "redstone_lamp" => Kind::Lamp,
        "repeater" => Kind::Repeater,
        "comparator" => Kind::Comparator,
        "lever" => Kind::Lever,
        "hopper" => Kind::Hopper,
        "tnt" => Kind::Tnt,
        "piston" => Kind::Piston { sticky: false },
        "sticky_piston" => Kind::Piston { sticky: true },
        "piston_head" => Kind::PistonHead,
        "moving_piston" => Kind::MovingPiston,
        "slime_block" => Kind::Slime,
        "honey_block" => Kind::Honey,
        "tripwire" => Kind::Tripwire,
        "tripwire_hook" => Kind::TripwireHook,
        "target" => Kind::Target,
        "observer" => Kind::Observer,
        "rail" => Kind::Rail,
        "powered_rail" | "activator_rail" => Kind::PoweredRail,
        "detector_rail" => Kind::DetectorRail,
        "light_weighted_pressure_plate" => Kind::WeightedPlate { max: 15 },
        "heavy_weighted_pressure_plate" => Kind::WeightedPlate { max: 150 },
        _ if n.ends_with("_button") => Kind::Button {
            ticks: if stone { 20 } else { 30 },
            wooden: !stone,
        },
        _ if n.ends_with("_pressure_plate") => Kind::Plate { wooden: !stone },
        _ if n.ends_with("_door") => Kind::Door { by_hand },
        _ if n.ends_with("_trapdoor") => Kind::Trapdoor { by_hand },
        _ if n.ends_with("_fence_gate") => Kind::Gate,
        _ => Kind::Other,
    }
}
