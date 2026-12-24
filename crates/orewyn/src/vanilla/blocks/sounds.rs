//! The sounds and block effects of the vanilla blocks, from `reports/behaviour.json`.

use std::collections::BTreeMap;

use orewyn_shared::world::behaviour::{Effect, FIZZ, Lid, Pistons, Signals, Sound, Vary};
use serde_json::Value;

use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::{State, flag};

/// Vanilla picks a pitch of 0.9 to 1 for doors and chests.
const WOBBLY: (f32, Vary) = (0.9, Vary::Up(0.1));

fn sound(id: u32, volume: f32, (pitch, vary): (f32, Vary)) -> Sound {
    Sound {
        id,
        volume,
        pitch,
        vary,
    }
}

const fn exactly(pitch: f32) -> (f32, Vary) {
    (pitch, Vary::No)
}

/// The sounds of the report.
pub(crate) struct Sounds {
    /// The place sound of each state, as vanilla plays it.
    place: Vec<Option<Sound>>,
    /// Open (or on) and close (or off) sound and block ID, by block name.
    toggles: BTreeMap<String, [u32; 3]>,
    /// The sound of using an item, by item name, and the sounds of buckets, by their own.
    used: BTreeMap<String, u32>,
}

fn id(v: &Value) -> Option<u32> {
    v.as_u64().and_then(|v| u32::try_from(v).ok())
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "vanilla's volumes and pitches are floats"
)]
fn number(v: &Value) -> f32 {
    v.as_f64().unwrap_or(1.0) as f32
}

/// A state's row: `[hardness, tool, lava, sound, volume, pitch]`.
fn place(row: &Value) -> Option<Sound> {
    Some(sound(
        id(&row[3])?,
        f32::midpoint(number(&row[4]), 1.0),
        exactly(number(&row[5]) * 0.8),
    ))
}

impl Sounds {
    /// The sounds of a piston that extends and one that contracts, and the block IDs of the
    /// plain and the sticky piston.
    pub(crate) fn pistons(&self) -> Option<Pistons> {
        let [extend, contract, plain] = *self.toggles.get("minecraft:piston")?;
        let [.., sticky] = *self.toggles.get("minecraft:sticky_piston")?;
        let play = |id, spread| sound(id, 0.5, (0.6, Vary::Up(spread)));
        Some(Pistons {
            sounds: [play(extend, 0.25), play(contract, 0.15)],
            blocks: [plain, sticky],
        })
    }

    /// What note blocks, bells and copper bulbs sound like, and their block IDs.
    pub(crate) fn signals(&self) -> Option<Signals> {
        let id = |key: &str| self.used.get(key).copied();
        Some(Signals {
            // One for each of vanilla's instruments; a custom head has no sound.
            notes: std::array::from_fn(|i| id(&format!("note.{i}"))),
            bell: id("block.bell.use")?,
            bulb: [
                id("block.copper_bulb.turn_off")?,
                id("block.copper_bulb.turn_on")?,
            ],
            note_block: id("id.note_block")?,
            bell_block: id("id.bell")?,
        })
    }

    pub fn new(doc: &Value) -> Option<Self> {
        let toggles = doc["toggles"].as_object()?.iter();
        let used = doc["use"].as_object()?.iter();
        Some(Self {
            place: doc["states"].as_array()?.iter().map(place).collect(),
            toggles: toggles
                .filter_map(|(n, v)| Some((n.clone(), [id(&v[0])?, id(&v[1])?, id(&v[2])?])))
                .collect(),
            used: used
                .filter_map(|(n, v)| Some((n.clone(), id(v)?)))
                .collect(),
        })
    }

    pub fn place(&self, state: State) -> Option<Sound> {
        self.place.get(state as usize).copied().flatten()
    }

    /// The sound of an item that was used, such as flint and steel.
    pub fn used(&self, item: &str) -> Option<Effect> {
        let pitch = match item {
            "minecraft:flint_and_steel" => (0.8, Vary::Up(0.4)),
            "minecraft:fire_charge" => (1.0, Vary::Around(0.2)),
            _ => exactly(1.0),
        };
        self.named(item, 1.0, pitch).map(Effect::Sound)
    }

    /// The sound of `key` in the report's `use` table.
    pub fn named(&self, key: &str, volume: f32, pitch: (f32, Vary)) -> Option<Sound> {
        Some(sound(*self.used.get(key)?, volume, pitch))
    }

    /// The sound of a block of `name` that opens or closes.
    fn toggle(&self, name: &str, class: Class, open: bool) -> Option<Sound> {
        let [on, off, _] = *self.toggles.get(name)?;
        let (volume, pitch) = match class {
            Class::Lever => (0.3, exactly(if open { 0.6 } else { 0.5 })),
            Class::Button | Class::Plate => (1.0, exactly(1.0)),
            Class::Door => (1.0, WOBBLY),
            Class::Container => (0.5, WOBBLY),
        };
        let id = if open { on } else { off };
        Some(sound(id, volume, pitch))
    }

    fn block_id(&self, name: &str) -> Option<u32> {
        self.toggles.get(name).map(|t| t[2])
    }
}

#[derive(Clone, Copy)]
enum Class {
    Door,
    Button,
    Lever,
    Plate,
    Container,
}

/// The property that a click or redstone switches, and how the block sounds then.
fn switch(w: &World<'_>, state: State) -> Option<(&'static str, Class)> {
    let is = |class| w.is(state, class);
    if is("DoorBlock") || is("TrapDoorBlock") || is("FenceGateBlock") {
        Some(("open", Class::Door))
    } else if is("ButtonBlock") {
        Some(("powered", Class::Button))
    } else if is("LeverBlock") {
        Some(("powered", Class::Lever))
    } else if is("PressurePlateBlock") {
        Some(("powered", Class::Plate))
    } else if is("WeightedPressurePlateBlock") {
        Some(("power", Class::Plate))
    } else {
        None
    }
}

/// The sound of a tripwire hook that a change of its line makes (`emitState`).
///
/// `ponytail:` the pitch of a detaching line is spread evenly over vanilla's range, not as
/// vanilla's division spreads it, and a hook that breaks is silent. Upgrade path: a pitch of
/// its own in `Vary`, and sounds that the block gives itself instead of its state change.
fn hook(w: &World<'_>, sounds: &Sounds, old: State, new: State) -> Option<Sound> {
    let is = |state, property| w.prop(state, property) == "true";
    let (powered, was_powered) = (is(new, "powered"), is(old, "powered"));
    let (attached, was_attached) = (is(new, "attached"), is(old, "attached"));
    let (event, pitch) = if powered && !was_powered {
        ("click_on", exactly(0.6))
    } else if was_powered && !powered {
        ("click_off", exactly(0.5))
    } else if attached && !was_attached {
        ("attach", exactly(0.7))
    } else if was_attached && !attached {
        ("detach", (1.09, Vary::Up(0.24)))
    } else {
        return None;
    };
    sounds.named(&format!("block.tripwire.{event}"), 0.4, pitch)
}

fn lava(w: &World<'_>, state: State) -> bool {
    w.name(state) == "minecraft:lava"
}

/// Whether lava meets water, or washes a block away.
fn fizzes(w: &World<'_>, old: State, new: State) -> bool {
    let stone = matches!(
        w.name(new),
        "minecraft:obsidian" | "minecraft:cobblestone" | "minecraft:basalt"
    );
    let from_water = w.name(new) == "minecraft:stone" && w.name(old) == "minecraft:water";
    let washed =
        lava(w, new) && w.prop(new, "level") != "0" && !lava(w, old) && !w.flag(old, flag::AIR);
    (stone && lava(w, old)) || from_water || washed
}

pub(crate) fn change_effect(
    w: &World<'_>,
    sounds: &Sounds,
    old: State,
    new: State,
) -> Option<Effect> {
    if fizzes(w, old, new) {
        return Some(Effect::Level {
            event: FIZZ,
            data: 0,
        });
    }
    if !w.same_block(old, new) {
        return None;
    }
    if w.is(new, "TripWireHookBlock") {
        return hook(w, sounds, old, new).map(Effect::Sound);
    }
    let (property, class) = switch(w, new)?;
    let is_on = |s| !matches!(w.prop(s, property), "false" | "0");
    let on = is_on(new);
    if on == is_on(old) {
        return None;
    }
    sounds.toggle(w.name(new), class, on).map(Effect::Sound)
}

/// Fire goes out without the sound of a broken block.
pub(crate) fn break_effect(w: &World<'_>, state: State) -> Option<Effect> {
    (!w.tagged(state, "fire")).then(|| Effect::broken(state))?
}

pub(crate) fn lid(w: &World<'_>, sounds: &Sounds, state: State, open: bool) -> Option<Lid> {
    let name = w.name(state);
    let barrel = w.is(state, "BarrelBlock");
    let moves = w.is(state, "ChestBlock")
        || w.is(state, "EnderChestBlock")
        || w.is(state, "ShulkerBoxBlock");
    if !barrel && !moves {
        return None;
    }
    Some(Lid {
        sound: sounds.toggle(name, Class::Container, open),
        event: moves.then(|| sounds.block_id(name)).flatten(),
        state: barrel.then(|| w.with(state, "open", if open { "true" } else { "false" })),
    })
}
