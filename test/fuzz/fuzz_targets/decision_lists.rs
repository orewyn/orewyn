//! Decision lists from a guest: random fields, kinds and values for every
//! event must be accepted or refused and merged, never panic the host.
#![no_main]

use std::collections::BTreeMap;

use libfuzzer_sys::fuzz_target;
use orewyn::kernel::events::resolve::{Decided, Defaults, resolve};
use orewyn::kernel::events::wire::{Datum, Decision, Modifier, Op, Step};
use orewyn::kernel::events::{Origin, ingest};
use orewyn::model::{SampleEntry, Text};
use orewyn::plugin::{Band, host_events};

fn datum(b: &[u8]) -> Datum {
    let n = i64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
    match b[8] % 6 {
        0 => Datum::Int(n),
        1 => Datum::Str(String::from_utf8_lossy(&b[9..]).into_owned()),
        2 => Datum::Text(Text::plain(String::from_utf8_lossy(&b[9..]).into_owned())),
        3 => Datum::Bytes(b[9..].to_vec()),
        4 => Datum::Entry(SampleEntry {
            name: String::from_utf8_lossy(&b[9..]).into_owned(),
            uuid: uuid::Uuid::from_u128(n as u128),
        }),
        _ => Datum::Flag,
    }
}

fn op(b: &[u8]) -> Op {
    let f = f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
    match b[9] % 11 {
        0 => Op::Allow,
        1 => Op::Cancel,
        2 => Op::Override(datum(b)),
        3 => Op::Set(datum(b)),
        4 => Op::Modify(Modifier::Plus(f)),
        5 => Op::Modify(Modifier::Times(f)),
        6 => Op::Modify(Modifier::Clamp(f, -f)),
        7 => Op::Add(datum(b)),
        8 => Op::Remove(datum(b)),
        9 => Op::Transform(Step::Prefix(Text::plain("x"))),
        _ => Op::Transform(Step::Color(String::from_utf8_lossy(&b[10..]).into_owned())),
    }
}

fuzz_target!(|data: &[u8]| {
    let events: Vec<_> = host_events()
        .iter()
        .filter(|e| !e.fields.is_empty())
        .collect();
    let Some((&pick, rest)) = data.split_first() else {
        return;
    };
    let def = events[usize::from(pick) % events.len()];
    let declared: BTreeMap<_, _> = def
        .fields
        .iter()
        .map(|f| (f.name.clone(), f.kinds.clone()))
        .collect();
    let mut decided = Vec::new();
    for (i, chunk) in rest.chunks(24).enumerate() {
        if chunk.len() < 12 {
            continue;
        }
        let field = &def.fields[usize::from(chunk[0]) % def.fields.len()];
        let d = Decision {
            field: field.name.clone(),
            op: op(chunk),
        };
        let band = [
            Band::Admin,
            Band::Protection,
            Band::Gameplay,
            Band::Cosmetic,
        ][i % 4];
        if let Ok(decision) = ingest::check(def, &declared, d, &|_| true) {
            let plugin = format!("f:p{}", i % 5).parse().unwrap();
            decided.push(Decided {
                origin: Origin {
                    band,
                    rank: u32::from(chunk[1] % 3),
                    plugin,
                },
                decision,
            });
        }
    }
    let _ = resolve(def, &decided, &BTreeMap::new(), &Defaults::default());
});
