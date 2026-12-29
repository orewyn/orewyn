//! What a player's break does beyond the loot of the block: vanilla's `playerWillDestroy`
//! and `playerDestroy` of ice, TNT and turtle eggs.

use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::ticks::TickRandom;

use super::write::Editor;
use crate::kernel::falling::FUSE;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{NamedSound, SoundCategory};

const TURTLE_EGG: &str = "minecraft:turtle_egg";
/// Keeps the random source of a cracking egg apart from the others.
const SALT: u64 = 0xE66;

impl Editor<'_> {
    fn name_of(&self, state: u32) -> Option<&str> {
        self.chunks.registry()?.block_name(state)
    }

    fn property_of(&self, state: u32, name: &str) -> Option<&str> {
        let mut properties = self.chunks.registry()?.state(state)?.pairs();
        properties.find(|(k, _)| *k == name).map(|(_, v)| v)
    }

    /// What the block of `state` leaves where a player breaks it. `destroys` is whether
    /// vanilla harvests the block: never in creative or with the wrong tool.
    pub(super) fn left_by_player(&self, pos: Pos, state: u32, destroys: bool, silk: bool) -> u32 {
        let left = self.left_behind(state, self.chunks.air());
        let special = match self.name_of(state).filter(|_| destroys) {
            // ponytail: Silk Touch stands for the enchantment tag `prevents_ice_melting`.
            // Upgrade path: keep the tag in the combat data, as data packs can change it.
            Some("minecraft:ice" | "minecraft:frosted_ice") if !silk => self.melted(pos),
            Some(TURTLE_EGG) => self.one_egg_less(state),
            _ => None,
        };
        special.unwrap_or(left)
    }

    /// The water of ice that melts: only over a block that holds it, and not where water
    /// boils away.
    fn melted(&self, [x, y, z]: Pos) -> Option<u32> {
        let below = self.chunks.state([x, y.saturating_sub(1), z])?;
        let holds = self.chunks.traits(below)?;
        let stays = !self.ultrawarm() && (holds.blocks_motion || holds.fluid);
        self.chunks.water().filter(|_| stays)
    }

    /// The stack of `state` with one egg taken, if more than one lies there.
    fn one_egg_less(&self, state: u32) -> Option<u32> {
        let eggs: u8 = self.property_of(state, "eggs")?.parse().ok()?;
        let fewer = eggs.checked_sub(1).filter(|n| *n > 0)?.to_string();
        let registry = self.chunks.registry()?;
        let properties: Vec<(&str, &str)> = registry
            .state(state)?
            .pairs()
            .map(|(k, v)| (k, if k == "eggs" { fewer.as_str() } else { v }))
            .collect();
        registry.state_id(TURTLE_EGG, &properties)
    }

    /// Primes TNT that is `unstable`, which `player` is about to break.
    pub(super) fn prime_unstable(&mut self, pos: Pos, state: u32, player: EntityId) {
        let unstable = self.name_of(state) == Some("minecraft:tnt")
            && self.property_of(state, "unstable") == Some("true");
        if unstable && self.spawn_loose_tnt(pos, FUSE, Some(player)) {
            self.hiss(pos);
        }
    }

    /// Whether the block of `state` is turtle eggs.
    pub(super) fn is_turtle_egg(&self, state: u32) -> bool {
        self.name_of(state) == Some(TURTLE_EGG)
    }
}

impl State {
    /// The sound of the egg that a player took, which all who are near hear.
    pub(super) fn hear_egg_break(&mut self, world: &str, pos: Pos) {
        let cell = pos.map(|v| i64::from(v).cast_unsigned());
        let mut random = TickRandom::new(&[self.tick, SALT, cell[0], cell[1], cell[2]]);
        let roll = u16::try_from(random.next_below(1 << 10)).unwrap_or_default();
        let sound = NamedSound {
            name: "minecraft:entity.turtle.egg_break".to_owned(),
            category: SoundCategory::Block,
            volume: 0.7,
            pitch: 0.9 + f32::from(roll) / 1024.0 * 0.2,
            seed: self.tick.cast_signed(),
        };
        let at = pos.map(|v| f64::from(v) + 0.5);
        self.play_named(world, at, &sound);
    }
}
