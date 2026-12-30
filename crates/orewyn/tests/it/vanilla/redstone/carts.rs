//! Every ride of `tests/vanilla/minecart`, compared tick by tick with what vanilla showed.

use std::fs;
use std::path::Path;

use orewyn::kernel::sim::Sim;
use serde_json::Value;

use super::circuits::read;
use super::kernel::contents;
use super::world::Vanilla;

/// How far a number may be from vanilla's: the positions and speeds are sums of the same
/// doubles, and the yaw comes from vanilla's table of `atan2`.
const SAME: f64 = 1.0e-9;
const SAME_YAW: f64 = 0.01;

fn position(v: &Value) -> [i32; 3] {
    [0, 1, 2].map(|i| i32::try_from(v[i].as_i64().unwrap()).unwrap())
}

fn doubles(v: &Value) -> [f64; 3] {
    [0, 1, 2].map(|i| v[i].as_f64().unwrap())
}

/// What differs between a cart and what vanilla showed of it.
fn differs(cart: ([f64; 3], [f64; 3], f32), want: &Value) -> Option<String> {
    let (position, velocity, yaw) = cart;
    let got = position.into_iter().chain(velocity);
    let same = got
        .enumerate()
        .all(|(i, v)| (v - want[i].as_f64().unwrap()).abs() <= SAME);
    let turn = (f64::from(yaw) - want[6].as_f64().unwrap()).rem_euclid(360.0);
    let same = same && turn.min(360.0 - turn) <= SAME_YAW;
    (!same).then(|| format!("{position:?} {velocity:?} {yaw} is not {want}"))
}

/// Summons the cart of an action, with its items and its fuel; `number` carts came before.
pub fn summon(sim: &mut Sim, vanilla: &Vanilla, action: &Value, number: usize) {
    let kind = action["kind"].as_str().unwrap_or("minecraft:minecart");
    assert!(sim.summon_cart(kind, doubles(&action["at"]), doubles(&action["motion"])));
    if let Some(items) = action.get("items") {
        sim.fill_cart(number, &contents(vanilla, items));
    }
    if let Some(from) = action.get("stoke") {
        sim.stoke_cart(number, doubles(from));
    }
}

/// Places the blocks of a case, each as often as its count says.
fn lay(sim: &mut Sim, vanilla: &Vanilla, case: &Value) {
    for block in case["blocks"].as_array().unwrap() {
        let state = vanilla
            .states
            .parse(block["state"].as_str().unwrap())
            .unwrap();
        let mut at = position(&block["at"]);
        for _ in 0..block["count"].as_u64().unwrap_or(1) {
            sim.place(at, state);
            match block["toward"].as_str() {
                Some("south") => at[2] += 1,
                _ => at[0] += 1,
            }
        }
    }
}

/// How one watch of `tick` differs from the recording, if it does.
fn watched(
    sim: &Sim,
    vanilla: &Vanilla,
    carts: &[([f64; 3], [f64; 3], f32)],
    watch: &Value,
    want: &Value,
    tick: usize,
) -> Option<String> {
    if let Some(number) = watch["cart"].as_u64() {
        let cart = carts.get(usize::try_from(number).unwrap());
        let why = match cart {
            Some(&cart) if !want.is_null() => differs(cart, want),
            None if want.is_null() => None,
            _ => Some(format!("{cart:?} is not {want}")),
        };
        return why.map(|why| format!("tick {tick}, cart {number}: {why}"));
    }
    let at = position(&watch["state"]);
    let got = sim.state(at).unwrap();
    let want = want.as_str().unwrap();
    (got != vanilla.states.parse(want).unwrap())
        .then(|| format!("tick {tick} at {at:?}: {got} is not {want}"))
}

/// The first tick and watch where a ride differs from the recording.
fn ride(vanilla: &Vanilla, case: &Value, recording: &Value) -> Option<String> {
    let mut sim = vanilla.sim(case);
    lay(&mut sim, vanilla, case);
    let mut summoned = 0;
    for (tick, seen) in recording["ticks"].as_array().unwrap().iter().enumerate() {
        if tick > 0 {
            for action in case["actions"].as_array().unwrap() {
                if action["tick"].as_u64() == Some(tick as u64 - 1) {
                    summon(&mut sim, vanilla, action, summoned);
                    summoned += 1;
                }
            }
            sim.tick();
        }
        let carts = sim.carts();
        let watches = case["watch"].as_array().unwrap();
        for (watch, want) in watches.iter().zip(seen.as_array().unwrap()) {
            if let Some(why) = watched(&sim, vanilla, &carts, watch, want, tick) {
                return Some(why);
            }
        }
    }
    None
}

#[test]
fn every_ride_matches_vanilla_on_every_tick() {
    let vanilla = Vanilla::load();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vanilla/minecart");
    let mut cases: Vec<_> = fs::read_dir(dir.join("cases"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    cases.sort();
    assert!(!cases.is_empty());
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|path| {
            let name = path.file_name().unwrap();
            let recording = read(&dir.join("recordings").join(name));
            let why = ride(&vanilla, &read(path), &recording)?;
            Some(format!("{}: {why}", name.display()))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
