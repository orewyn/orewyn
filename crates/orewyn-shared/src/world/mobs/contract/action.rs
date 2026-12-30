//! What each mob of a batch does.

#![allow(
    clippy::option_option,
    reason = "the outer one is for bytes that are not valid, the inner one for a value that is absent"
)]

use alloc::vec::Vec;

use super::parts::{maybe, point, put_id, put_maybe, put_point, take_id};
use crate::nbt;
use crate::world::db::Wire;
use crate::world::mobs::{Curl, DoorStrike, Fuse, Graze, Jet, MobAction, MobGesture, MobLooks};
use crate::world::physics::Drive;

/// What one mob of a batch does.
#[derive(Debug, Clone, PartialEq)]
pub struct MobAnswer {
    /// The number of the mob in the batch.
    pub number: u64,
    /// What it does.
    pub action: MobAction,
}

const GRAZES: [Graze; 2] = [Graze::Starts, Graze::Bites];
const CURLS: [Curl; 5] = [
    Curl::Rolls,
    Curl::Hides,
    Curl::Peeks,
    Curl::Unrolls,
    Curl::Stands,
];
const FUSES: [Fuse; 3] = [Fuse::Swells, Fuse::Shrinks, Fuse::Explodes];

/// Writes `value` as 0 for none, else its place in `all` counted from 1.
fn put_one_of<T: PartialEq>(value: Option<T>, all: &[T], out: &mut Vec<u8>) {
    let at = value
        .and_then(|v| all.iter().position(|a| *a == v))
        .map_or(0, |n| n + 1);
    u8::try_from(at).unwrap_or(0).put(out);
}

fn one_of<T: Copy>(all: &[T], input: &mut &[u8]) -> Option<Option<T>> {
    match usize::from(u8::take(input)?) {
        0 => Some(None),
        n => all.get(n - 1).copied().map(Some),
    }
}

fn put_jet(jet: Option<Jet>, out: &mut Vec<u8>) {
    match jet {
        None => 0_u8.put(out),
        Some(Jet::Starts) => 1_u8.put(out),
        Some(Jet::Push(velocity)) => {
            2_u8.put(out);
            put_point(velocity.into(), out);
        }
        Some(Jet::Glide) => 3_u8.put(out),
    }
}

fn jet(input: &mut &[u8]) -> Option<Option<Jet>> {
    Some(match u8::take(input)? {
        0 => None,
        1 => Some(Jet::Starts),
        2 => Some(Jet::Push(point(input)?.into())),
        3 => Some(Jet::Glide),
        _ => return None,
    })
}

fn put_drive(drive: &Drive, out: &mut Vec<u8>) {
    for v in [drive.side, drive.ahead, drive.speed] {
        v.put(out);
    }
    u8::from(drive.jump).put(out);
    u8::from(drive.floats).put(out);
    drive.flight.put(out);
}

fn drive(input: &mut &[u8]) -> Option<Drive> {
    Some(Drive {
        side: f32::take(input)?,
        ahead: f32::take(input)?,
        speed: f32::take(input)?,
        jump: u8::take(input)? != 0,
        floats: u8::take(input)? != 0,
        flight: Wire::take(input)?,
    })
}

/// The most bytes of the looks of one mob: every key that a type has, several times.
const MAX_LOOKS: usize = 1_024;

/// Writes the looks as a length and binary NBT, or a length of 0 for none.
fn put_looks(looks: &MobLooks, out: &mut Vec<u8>) {
    let bytes = if looks.is_empty() {
        Vec::new()
    } else {
        nbt::write_unnamed(looks.values())
    };
    bytes.put(out);
}

fn looks(input: &mut &[u8]) -> Option<MobLooks> {
    let bytes = Vec::<u8>::take(input)?;
    match bytes.len() {
        0 => Some(MobLooks::default()),
        1..=MAX_LOOKS => nbt::read_unnamed(&bytes).ok().map(MobLooks::from_values),
        _ => None,
    }
}

impl Wire for MobAnswer {
    fn put(&self, out: &mut Vec<u8>) {
        let a = &self.action;
        self.number.put(out);
        a.yaw.put(out);
        for v in <[f32; 2]>::from(a.head) {
            v.put(out);
        }
        put_drive(&a.drive, out);
        u8::from(a.mate.is_some()).put(out);
        if let Some(mate) = a.mate {
            put_id(mate, out);
        }
        a.baby.put(out);
        u8::from(a.lays).put(out);
        a.hop.put(out);
        u8::from(a.teleport.is_some()).put(out);
        if let Some(to) = a.teleport {
            put_point(to.into(), out);
        }
        a.target.put(out);
        a.attack.put(out);
        put_maybe(a.enter, out);
        u8::from(a.gathered).put(out);
        put_one_of(a.graze, &GRAZES, out);
        u8::from(a.door.is_some()).put(out);
        if let Some(door) = a.door {
            put_point(door.at.into(), out);
            door.ticks.put(out);
        }
        put_jet(a.jet, out);
        put_one_of(a.curl, &CURLS, out);
        put_one_of(a.fuse, &FUSES, out);
        put_looks(&a.looks, out);
        u8::from(a.take.is_some()).put(out);
        if let Some(item) = a.take {
            put_id(item, out);
        }
        put_maybe(a.throw_item, out);
        u8::from(a.consumes).put(out);
        a.answer.put(out);
        a.becomes.put(out);
        u8::from(a.throws).put(out);
        u8::from(a.tames).put(out);
        a.attributes.put(out);
        a.wants.put(out);
        u8::from(a.duplicate).put(out);
        u8::from(a.keep).put(out);
        a.level_event.put(out);
        put_one_of(a.gesture, &MobGesture::ALL, out);
        a.turns_away.put(out);
        a.aims.put(out);
        a.throws_back.put(out);
        a.heads.iter().for_each(|head| head.put(out));
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        let number = u64::take(input)?;
        let yaw = f32::take(input)?;
        let head = [f32::take(input)?, f32::take(input)?];
        let drive = drive(input)?;
        let mate = match u8::take(input)? {
            0 => None,
            _ => Some(take_id(input)?),
        };
        let baby = Wire::take(input)?;
        let lays = u8::take(input)? != 0;
        let hop = Wire::take(input)?;
        let teleport = maybe(input)?;
        let target = Wire::take(input)?;
        let attack = Wire::take(input)?;
        let enter = maybe(input)?;
        let gathered = u8::take(input)? != 0;
        let graze = one_of(&GRAZES, input)?;
        let door = match u8::take(input)? {
            0 => None,
            _ => Some(DoorStrike {
                at: point(input)?.into(),
                ticks: u32::take(input)?,
            }),
        };
        let action = MobAction {
            yaw,
            head: head.into(),
            drive,
            mate,
            baby,
            lays,
            hop,
            teleport,
            target,
            attack,
            enter,
            gathered,
            graze,
            door,
            jet: jet(input)?,
            curl: one_of(&CURLS, input)?,
            fuse: one_of(&FUSES, input)?,
            looks: looks(input)?,
            take: match u8::take(input)? {
                0 => None,
                _ => Some(take_id(input)?),
            },
            throw_item: maybe(input)?,
            consumes: u8::take(input)? != 0,
            answer: Wire::take(input)?,
            becomes: Wire::take(input)?,
            throws: u8::take(input)? != 0,
            tames: u8::take(input)? != 0,
            attributes: Wire::take(input)?,
            wants: Wire::take(input)?,
            duplicate: u8::take(input)? != 0,
            keep: u8::take(input)? != 0,
            level_event: Wire::take(input)?,
            gesture: one_of(&MobGesture::ALL, input)?,
            turns_away: Wire::take(input)?,
            aims: Wire::take(input)?,
            throws_back: Wire::take(input)?,
            heads: [Wire::take(input)?, Wire::take(input)?, Wire::take(input)?],
        };
        Some(Self { number, action })
    }
}
