//! A deed of the kernel as the trigger events and facts of `vanilla::progress`.

use orewyn_shared::world::BiomeRegistry;

use crate::model::{BlockDeed, Deed, DeedBlock, DeedItem, Doer, Whereabouts};
use crate::vanilla::progress::{Fact, Id, Trigger, TriggerEvent};

mod items;
mod moves;
mod strikes;

/// The identifier, or `Absent` for a name that is none.
fn id(name: &str) -> Fact {
    Id::parse(name).map_or(Fact::Absent, Fact::Id)
}

fn item(stack: &DeedItem) -> Fact {
    Fact::record([
        ("id", id(&stack.name)),
        ("count", Fact::Number(stack.count.into())),
    ])
}

fn held(stack: Option<&DeedItem>) -> Fact {
    stack.map_or(Fact::Absent, item)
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

fn player(biomes: &BiomeRegistry, doer: &Doer) -> Fact {
    let slots = ["mainhand", "offhand", "head", "chest", "legs", "feet"];
    let worn = slots
        .into_iter()
        .zip(&doer.equipment)
        .map(|(slot, stack)| (slot, held(stack.as_ref())));
    let stepping_on = doer.stepping_on.as_ref().map_or(Fact::Absent, |(on, at)| {
        place(biomes, at).with("block", block(on))
    });
    Fact::record([
        ("type", id("minecraft:player")),
        ("location", place(biomes, &doer.at)),
        ("stepping_on", stepping_on),
        ("equipment", Fact::record(worn)),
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

fn inventory(
    event: TriggerEvent,
    changed: &DeedItem,
    items: &[DeedItem],
    [occupied, full, empty]: [u32; 3],
) -> TriggerEvent {
    let count = |n: u32| Fact::Number(n.into());
    let slots = Fact::record([
        ("occupied", count(occupied)),
        ("full", count(full)),
        ("empty", count(empty)),
    ]);
    event
        .with("changed", item(changed))
        .with("items", Fact::List(items.iter().map(item).collect()))
        .with("slots", slots)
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
        .with("tool", held(tool))
        .with("smokey", Fact::Bool(smokey));
    event(trigger).with("location", location)
}

/// Two animals of a type had a baby of it.
fn bred(event: TriggerEvent, kind: &str) -> TriggerEvent {
    let animal = || Fact::record([("type", id(kind))]);
    event
        .with("parent", animal())
        .with("partner", animal())
        .with("child", animal())
}

/// The event of a deed with animals of one type.
fn animals(event: &dyn Fn(Trigger) -> TriggerEvent, deed: &Deed, kind: &str) -> TriggerEvent {
    if matches!(deed, Deed::TamedAnimal(_)) {
        let tamed = Fact::record([("type", id(kind))]);
        return event(Trigger::TameAnimal).with("entity", tamed);
    }
    bred(event(Trigger::BredAnimals), kind)
}

/// The event of an item in use, with what the player sees through it.
fn using(me: &Fact, used: &DeedItem, looking_at: Option<&str>) -> TriggerEvent {
    let seen = looking_at.map_or(Fact::Absent, |kind| Fact::record([("type", id(kind))]));
    TriggerEvent::new(Trigger::UsingItem)
        .with("player", me.clone().with("looking_at", seen))
        .with("item", item(used))
}

/// The events that a deed is, each with the player's own facts.
pub(super) fn events(biomes: &BiomeRegistry, doer: &Doer, deed: &Deed) -> Vec<TriggerEvent> {
    let me = player(biomes, doer);
    let event = |trigger| TriggerEvent::new(trigger).with("player", me.clone());
    let one = |trigger, key, fact| vec![event(trigger).with(key, fact)];
    match deed {
        Deed::Second => vec![event(Trigger::Tick), event(Trigger::Location)],
        Deed::SleptInBed => vec![event(Trigger::SleptInBed)],
        Deed::BredAnimals(kind) | Deed::TamedAnimal(kind) => vec![animals(&event, deed, kind)],
        Deed::Enchanted {
            item: enchanted,
            levels,
        } => vec![
            event(Trigger::EnchantedItem)
                .with("item", item(enchanted))
                .with("levels", Fact::Number((*levels).into())),
        ],
        Deed::BrewedPotion(potion) => one(Trigger::BrewedPotion, "potion", id(potion)),
        Deed::EffectsChanged(active) => one(Trigger::EffectsChanged, "effects", effects(active)),
        Deed::ShotCrossbow(crossbow) => one(Trigger::ShotCrossbow, "item", item(crossbow)),
        Deed::UsedTotem(totem) => one(Trigger::UsedTotem, "item", item(totem)),
        Deed::UsingItem {
            item: used,
            looking_at,
        } => vec![using(&me, used, looking_at.as_deref())],
        Deed::UsedEnderEye { target } => {
            let distance = on_the_ground(doer.at.position, *target);
            one(Trigger::UsedEnderEye, "distance", distance)
        }
        Deed::Inventory {
            changed,
            items,
            slots,
        } => vec![inventory(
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
        | Deed::Fell { .. }
        | Deed::FellAfterExplosion { .. }
        | Deed::SlidDown(_)
        | Deed::Levitated { .. } => moves::events(biomes, &event, doer, deed),
        Deed::Hit { .. }
        | Deed::Killed { .. }
        | Deed::KilledByPlayer(_)
        | Deed::KilledByArrow { .. }
        | Deed::HitTarget { .. }
        | Deed::Summoned(_)
        | Deed::LightningStrike { .. }
        | Deed::ChanneledLightning { .. } => strikes::events(&event, doer, deed),
        Deed::FilledBucket(_)
        | Deed::Fished { .. }
        | Deed::Durability { .. }
        | Deed::ConstructBeacon(_)
        | Deed::ContainerLoot(_)
        | Deed::Crafted(_)
        | Deed::Unlocked(_)
        | Deed::Traded { .. } => items::events(&event, deed),
    }
}
