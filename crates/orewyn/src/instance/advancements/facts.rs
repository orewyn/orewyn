//! A deed of the kernel as the trigger events and facts of `vanilla::progress`.

use orewyn_shared::world::BiomeRegistry;

use crate::model::item::ItemData;
use crate::model::{BlockDeed, Deed, DeedBlock, DeedItem, DeedVehicle, Doer, Whereabouts};
use crate::vanilla::progress::{Fact, Id, Trigger, TriggerEvent};

mod entity;
mod items;
mod moves;
mod stack;
mod strikes;

use entity::animals;
use stack::{held, inventory, item};

/// The names of the slots of [`Doer::equipment`].
const SLOTS: [&str; 6] = ["mainhand", "offhand", "head", "chest", "legs", "feet"];

/// The stacks of the six slots as a condition on `equipment` reads them.
fn worn(items: &ItemData, equipment: &[Option<DeedItem>; 6]) -> Fact {
    let slots = SLOTS.into_iter().zip(equipment);
    Fact::record(slots.map(|(slot, stack)| (slot, held(items, stack.as_ref()))))
}

/// The identifier, or `Absent` for a name that is none.
fn id(name: &str) -> Fact {
    Id::parse(name).map_or(Fact::Absent, Fact::Id)
}

fn position([x, y, z]: [f64; 3]) -> Fact {
    Fact::record([
        ("x", Fact::Number(x)),
        ("y", Fact::Number(y)),
        ("z", Fact::Number(z)),
    ])
}

fn place(biomes: &BiomeRegistry, at: &Whereabouts) -> Fact {
    let fact = Fact::record([
        ("position", position(at.position)),
        ("dimension", id(&at.dimension)),
    ]);
    let structures = at.structures.iter().map(|s| id(s)).collect();
    let fact = fact.with("structures", Fact::List(structures));
    let biome = at.biome.and_then(|b| biomes.name(b));
    match biome {
        Some(biome) => fact.with("biome", id(biome)),
        None => fact,
    }
}

fn block(block: &DeedBlock) -> Fact {
    let state = block
        .state
        .iter()
        .map(|(k, v)| (k.clone(), Fact::Text(v.clone().into())));
    Fact::record([("id", id(&block.name)), ("state", Fact::record(state))])
}

/// The vehicle as a condition on `vehicle` and its `passenger` reads it.
fn vehicle(vehicle: &DeedVehicle) -> Fact {
    let riders = vehicle.passengers.iter();
    let riders = riders.map(|kind| Fact::record([("type", id(kind))]));
    Fact::record([
        ("type", id(&vehicle.kind)),
        ("passenger", Fact::List(riders.collect())),
    ])
}

fn player(biomes: &BiomeRegistry, items: &ItemData, doer: &Doer) -> Fact {
    let stepping_on = doer.stepping_on.as_ref().map_or(Fact::Absent, |(on, at)| {
        place(biomes, at).with("block", block(on))
    });
    Fact::record([
        ("type", id("minecraft:player")),
        ("location", place(biomes, &doer.at)),
        ("stepping_on", stepping_on),
        ("equipment", worn(items, &doer.equipment)),
        (
            "vehicle",
            doer.vehicle.as_ref().map_or(Fact::Absent, vehicle),
        ),
    ])
}

/// How far the column `x`, `z` is from `from`, as vanilla measures it for an eye of ender.
fn on_the_ground([fx, _, fz]: [f64; 3], [x, z]: [i32; 2]) -> Fact {
    Fact::Number((f64::from(x) - fx).hypot(f64::from(z) - fz))
}

/// How far `to` is from `from`, by each axis, on the ground and in a line.
fn distance([fx, fy, fz]: [f64; 3], [tx, ty, tz]: [f64; 3]) -> Fact {
    let (x, y, z) = ((tx - fx).abs(), (ty - fy).abs(), (tz - fz).abs());
    let flat = x.hypot(z);
    Fact::record([
        ("x", Fact::Number(x)),
        ("y", Fact::Number(y)),
        ("z", Fact::Number(z)),
        ("horizontal", Fact::Number(flat)),
        ("absolute", Fact::Number(flat.hypot(y))),
    ])
}

/// The status effects by their ID, as a condition names them.
fn effects(active: &[(String, u8, i32)]) -> Fact {
    Fact::record(active.iter().map(|(name, amplifier, duration)| {
        let values = Fact::record([
            ("amplifier", Fact::Number((*amplifier).into())),
            ("duration", Fact::Number((*duration).into())),
        ]);
        (format!("minecraft:{name}"), values)
    }))
}

/// The event of a block that was placed or used.
fn block_use(
    items: &ItemData,
    event: &impl Fn(Trigger) -> TriggerEvent,
    how: BlockDeed,
    at: Fact,
    used: &DeedBlock,
    tool: Option<&DeedItem>,
    smokey: bool,
) -> TriggerEvent {
    let trigger = match how {
        BlockDeed::Placed => Trigger::PlacedBlock,
        BlockDeed::ItemUsedOn => Trigger::ItemUsedOnBlock,
        BlockDeed::Used => Trigger::AnyBlockUse,
        BlockDeed::UsedWithoutItem => Trigger::DefaultBlockUse,
    };
    let location = at
        .with("block", block(used))
        .with("tool", held(items, tool))
        .with("smokey", Fact::Bool(smokey));
    event(trigger).with("location", location)
}

/// `event` with the item that was enchanted and what it cost.
fn enchanted(data: &ItemData, event: TriggerEvent, stack: &DeedItem, levels: u8) -> TriggerEvent {
    event
        .with("item", item(data, stack))
        .with("levels", Fact::Number(levels.into()))
}

/// The event of an item in use, with what the player sees through it.
fn using(items: &ItemData, me: &Fact, used: &DeedItem, looking_at: Option<&str>) -> TriggerEvent {
    let seen = looking_at.map_or(Fact::Absent, |kind| Fact::record([("type", id(kind))]));
    TriggerEvent::new(Trigger::UsingItem)
        .with("player", me.clone().with("looking_at", seen))
        .with("item", item(items, used))
}

/// A change of effects, with the type of who gave the new one.
fn effect_change(
    event: &dyn Fn(Trigger) -> TriggerEvent,
    active: &[(String, u8, i32)],
    source: Option<&str>,
) -> TriggerEvent {
    let source = source.map_or(Fact::Absent, |kind| Fact::record([("type", id(kind))]));
    let changed = event(Trigger::EffectsChanged).with("effects", effects(active));
    changed.with("source", source)
}

/// The events that a deed is, each with the player's own facts.
pub(super) fn events(
    biomes: &BiomeRegistry,
    data: &ItemData,
    doer: &Doer,
    deed: &Deed,
) -> Vec<TriggerEvent> {
    let me = player(biomes, data, doer);
    let event = |trigger| TriggerEvent::new(trigger).with("player", me.clone());
    let one = |trigger, key, fact| vec![event(trigger).with(key, fact)];
    match deed {
        Deed::Second => vec![event(Trigger::Tick), event(Trigger::Location)],
        Deed::SleptInBed => vec![event(Trigger::SleptInBed)],
        Deed::StartedRiding => vec![event(Trigger::StartedRiding)],
        Deed::AvoidedVibration => vec![event(Trigger::AvoidVibration)],
        Deed::BredAnimals(_) | Deed::TamedAnimal(_) => animals(biomes, data, &event, doer, deed),
        Deed::Enchanted { item, levels } => {
            let told = event(Trigger::EnchantedItem);
            vec![enchanted(data, told, item, *levels)]
        }
        Deed::BrewedPotion(potion) => one(Trigger::BrewedPotion, "potion", id(potion)),
        Deed::EffectsChanged(active, by) => vec![effect_change(&event, active, by.as_deref())],
        Deed::ShotCrossbow(crossbow) => one(Trigger::ShotCrossbow, "item", item(data, crossbow)),
        Deed::UsedTotem(totem) => one(Trigger::UsedTotem, "item", item(data, totem)),
        Deed::UsingItem {
            item: used,
            looking_at,
        } => vec![using(data, &me, used, looking_at.as_deref())],
        Deed::UsedEnderEye { target } => {
            let distance = on_the_ground(doer.at.position, *target);
            one(Trigger::UsedEnderEye, "distance", distance)
        }
        Deed::Inventory {
            changed,
            items,
            slots,
        } => vec![inventory(
            data,
            event(Trigger::InventoryChanged),
            changed,
            items,
            *slots,
        )],
        Deed::Block {
            how,
            block,
            at,
            tool,
            smokey,
        } => vec![block_use(
            data,
            &event,
            *how,
            place(biomes, at),
            block,
            tool.as_ref(),
            *smokey,
        )],
        Deed::Entered(_)
        | Deed::ChangedDimension { .. }
        | Deed::NetherTravel { .. }
        | Deed::RodeInLava { .. }
        | Deed::Fell { .. }
        | Deed::FellAfterExplosion { .. }
        | Deed::SlidDown(_)
        | Deed::Levitated { .. } => moves::events(biomes, &event, doer, deed),
        Deed::Hit { .. }
        | Deed::Killed { .. }
        | Deed::KilledByPlayer(_)
        | Deed::KilledByArrow { .. }
        | Deed::Speared { .. }
        | Deed::HitTarget { .. }
        | Deed::Summoned(_)
        | Deed::LightningStrike { .. }
        | Deed::ChanneledLightning { .. } => strikes::events(biomes, data, &event, doer, deed),
        Deed::ConsumedItem(_)
        | Deed::FilledBucket(_)
        | Deed::Fished { .. }
        | Deed::Durability { .. }
        | Deed::ConstructBeacon(_)
        | Deed::ContainerLoot(_)
        | Deed::Crafted { .. }
        | Deed::Unlocked(_)
        | Deed::Traded { .. }
        | Deed::ShearedEquipment(..) => items::events(data, &event, deed),
    }
}
