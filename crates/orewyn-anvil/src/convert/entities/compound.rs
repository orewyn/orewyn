//! One entity and its riders, from and to their compound.

use crate::wire::{Nbt, NbtCompound, encode_to_vec};
use orewyn_shared::world::mobs::Life;
use orewyn_shared::world::{SavedEntity, SavedLoose};

use super::{MARK, cloud, effects, shot, state, tame};
use crate::convert::{bad, leash};
use crate::entity::{Entity, ExperienceOrb, Family, Item};
use crate::error::AnvilError;

const PERSISTENT: &str = "PersistenceRequired";
const AGE: &str = "Age";
const LOVE: &str = "InLove";
pub(crate) const LEASH: &str = "leash";
const HURT: &str = "Health";
/// What vanilla gives a new item or orb.
const HEALTH: i16 = 5;

/// An entity with a type, a UUID and a position, whose riders have them too.
pub(crate) fn read(nbt: &NbtCompound) -> Option<SavedEntity> {
    let entity = Entity::decode(nbt);
    let id = entity.id.as_deref()?;
    let passengers = riders(nbt)?;
    let loose = match &entity.family {
        Family::Item(item) => Some(SavedLoose {
            item: encode_to_vec(item.stack.as_ref()?),
            value: 0,
            age: item.age.unwrap_or_default().into(),
            delay: item.pickup_delay.unwrap_or_default().into(),
            owner: owner(nbt),
        }),
        Family::ExperienceOrb(orb) => Some(SavedLoose {
            item: Vec::new(),
            value: u32::try_from(orb.value?).ok()?,
            age: orb.age.unwrap_or_default().into(),
            delay: 0,
            owner: None,
        }),
        _ => None,
    };
    let mut uuid = [0; 16];
    let parts = uuid.as_chunks_mut::<4>().0.iter_mut();
    for (out, part) in parts.zip(entity.base.uuid?) {
        *out = part.to_be_bytes();
    }
    // An item and an orb have an `Age` of their own.
    let animal = |key| match nbt.get(key) {
        Some(Nbt::Int(v)) if loose.is_none() => *v,
        _ => 0,
    };
    let life = Life {
        age: animal(AGE),
        love: u16::try_from(animal(LOVE)).unwrap_or_default(),
    };
    Some(SavedEntity {
        kind: id.strip_prefix("minecraft:").unwrap_or(id).to_owned(),
        uuid,
        position: entity.base.pos?.into(),
        motion: entity.base.motion.unwrap_or_default().into(),
        rotation: entity.base.rotation.unwrap_or_default().into(),
        on_ground: entity.base.on_ground.unwrap_or_default(),
        persistent: matches!(nbt.get(PERSISTENT), Some(Nbt::Byte(1))),
        leash: leash::read(nbt),
        life,
        tame: tame::read(nbt),
        // An item and an orb have a `Health` of their own, which is a short.
        health: match nbt.get(HURT) {
            Some(Nbt::Float(health)) => Some(*health),
            _ => None,
        },
        effects: effects::read(nbt),
        absorption: effects::absorption(nbt),
        loose,
        shot: shot::read(id, nbt).map(Box::new),
        cloud: cloud::read(id, nbt).map(Box::new),
        state: nbt
            .get(MARK)
            .and_then(Nbt::as_compound)
            .map(|c| Box::new(state::read(c))),
        tags: entity.base.tags.unwrap_or_default(),
        passengers,
        nbt: encode_to_vec(nbt),
    })
}

/// Who rides what `nbt` is of; `None` if one of them cannot be read.
pub(crate) fn riders(nbt: &NbtCompound) -> Option<Vec<SavedEntity>> {
    match nbt.get("Passengers") {
        Some(Nbt::List(list)) => list
            .items()
            .iter()
            .map(|p| read(p.as_compound()?))
            .collect(),
        _ => Some(Vec::new()),
    }
}

/// `riders` as what a vehicle states as its passengers.
pub(crate) fn passengers(riders: &[SavedEntity], what: &str) -> Result<Vec<Entity>, AnvilError> {
    riders
        .iter()
        .map(|p| Ok(Entity::decode(&write(p, what)?)))
        .collect()
}

/// The compound of an entity: what was loaded, with what the running world knows now.
pub(crate) fn write(saved: &SavedEntity, what: &str) -> Result<NbtCompound, AnvilError> {
    let mut entity = if saved.nbt.is_empty() {
        Entity::default()
    } else {
        let original = stored(&saved.nbt, what)?;
        // One that did not change is written as it was, with its keys in their order.
        if read(&original).as_ref() == Some(saved) {
            return Ok(original);
        }
        Entity::decode(&original)
    };
    entity.id = Some(format!("minecraft:{}", saved.kind));
    let mut uuid = [0; 4];
    for (out, part) in uuid.iter_mut().zip(saved.uuid.as_chunks::<4>().0) {
        *out = i32::from_be_bytes(*part);
    }
    entity.base.uuid = Some(uuid);
    entity.base.pos = Some(saved.position.into());
    // A field that was left out stays left out while it has its default, so that an entity
    // that did not change is written as it was.
    let new = saved.nbt.is_empty();
    keep(&mut entity.base.motion, saved.motion.into(), new);
    keep(&mut entity.base.rotation, saved.rotation.into(), new);
    keep(&mut entity.base.on_ground, saved.on_ground, new);
    entity.base.tags = (!saved.tags.is_empty()).then(|| saved.tags.clone());
    if let Some(loose) = &saved.loose {
        hold(&mut entity, loose, new, what)?;
    }
    entity.passengers = passengers(&saved.passengers, what)?;
    let mut out = entity.encode();
    if saved.persistent {
        out.insert(PERSISTENT, Nbt::Byte(1));
    } else if matches!(out.get(PERSISTENT), Some(Nbt::Byte(1))) {
        out.remove(PERSISTENT);
    }
    if saved.loose.is_none() {
        write_life(&mut out, saved);
    }
    if let Some(tame) = saved.tame {
        tame::write(&mut out, &saved.kind, tame);
    }
    if let Some(health) = saved.health {
        out.insert(HURT, Nbt::Float(health));
    }
    effects::write(&mut out, saved);
    cloud::write(saved.cloud.as_deref(), &mut out);
    leash::write(&mut out, saved.leash);
    out.remove(MARK);
    if let Some(state) = &saved.state {
        let mut mark = state::write(state, what)?;
        if let Some(flying) = &saved.shot {
            shot::write(flying, &mut out, &mut mark, what)?;
        }
        out.insert(MARK, Nbt::Compound(mark));
    }
    Ok(out)
}

/// Writes the age and the love of an animal; a zero only where the key is already.
fn write_life(out: &mut NbtCompound, saved: &SavedEntity) {
    for (key, value) in [(AGE, saved.life.age), (LOVE, saved.life.love.into())] {
        // A tadpole counts its age up by itself, so what it was read with stays.
        let own = key == AGE && saved.kind == "tadpole";
        if !own && (value != 0 || out.get(key).is_some()) {
            out.insert(key, Nbt::Int(value));
        }
    }
}

fn keep<T: Default + PartialEq>(field: &mut Option<T>, value: T, new: bool) {
    if new || field.is_some() || value != T::default() {
        *field = Some(value);
    }
}

pub(super) fn stored(mut bytes: &[u8], what: &str) -> Result<NbtCompound, AnvilError> {
    NbtCompound::decode_stored(&mut bytes).map_err(|e| bad(what, format!("an entity: {e}")))
}

/// Writes what an item or an orb holds into its family.
fn hold(entity: &mut Entity, loose: &SavedLoose, new: bool, what: &str) -> Result<(), AnvilError> {
    let age = i16::try_from(loose.age).unwrap_or(i16::MAX);
    if loose.item.is_empty() {
        if !matches!(entity.family, Family::ExperienceOrb(_)) {
            entity.family = Family::ExperienceOrb(Box::<ExperienceOrb>::default());
        }
        if let Family::ExperienceOrb(orb) = &mut entity.family {
            orb.value = Some(i16::try_from(loose.value).unwrap_or(i16::MAX));
            keep(&mut orb.age, age, new);
            if new {
                orb.health = Some(HEALTH);
            }
        }
        return Ok(());
    }
    if !matches!(entity.family, Family::Item(_)) {
        entity.family = Family::Item(Box::<Item>::default());
    }
    if let Family::Item(item) = &mut entity.family {
        item.stack = Some(stored(&loose.item, what)?);
        keep(&mut item.age, age, new);
        let delay = i16::try_from(loose.delay).unwrap_or(i16::MAX);
        keep(&mut item.pickup_delay, delay, new);
        if let Some(owner) = loose.owner {
            let (parts, _) = owner.as_chunks::<4>();
            item.owner = Some(std::array::from_fn(|i| i32::from_be_bytes(parts[i])));
        }
        if new {
            item.health = Some(HEALTH);
        }
    }
    Ok(())
}

pub(super) fn owner(c: &NbtCompound) -> Option<[u8; 16]> {
    uuid_of(c, "Owner")
}

/// A UUID that vanilla wrote as an int array under `key`.
pub(super) fn uuid_of(c: &NbtCompound, key: &str) -> Option<[u8; 16]> {
    let Some(Nbt::IntArray(ints)) = c.get(key) else {
        return None;
    };
    let ints: [i32; 4] = ints.as_slice().try_into().ok()?;
    let mut uuid = [0; 16];
    for (out, part) in uuid.as_chunks_mut::<4>().0.iter_mut().zip(ints) {
        *out = part.to_be_bytes();
    }
    Some(uuid)
}

/// A UUID as vanilla's int array.
pub(super) fn uuid_ints(uuid: [u8; 16]) -> Nbt {
    let ints = uuid.as_chunks::<4>().0.iter();
    Nbt::IntArray(ints.map(|p| i32::from_be_bytes(*p)).collect())
}
