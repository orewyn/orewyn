//! What the actions of a case do on a host.

use serde_json::Value;

use super::circuits::pos;
use super::rig::Rig;

pub fn act(w: &mut impl Rig, action: &Value) {
    let kind = action["do"].as_str().unwrap();
    // A summoned cart stands between blocks, so it has no block position.
    if kind == "summon" {
        return w.summon(action);
    }
    if kind == "time" {
        return w.set_day_time(action["value"].as_u64().unwrap());
    }
    let at = pos(&action["at"]);
    match kind {
        "set" => w.set(at, w.parse(action["state"].as_str().unwrap())),
        "place" => w.place(at, w.parse(action["state"].as_str().unwrap())),
        "break" => w.set(at, 0),
        "use" => w.use_block(at),
        "enter" => {
            let count = action["count"].as_u64().unwrap_or(1);
            w.entities(at, u32::try_from(count).unwrap());
        }
        "leave" => w.entities(at, 0),
        "page" => {
            let page = action["value"].as_i64().unwrap();
            w.turn_page(at, i32::try_from(page).unwrap());
        }
        "cart" => w.cart(at),
        "land" => w.land(at),
        "shoot" => {
            let three =
                |key: &str| [0, 1, 2].map(|i| action[key][i].as_f64().expect("three numbers"));
            let arrow = action["kind"].as_str().is_none_or(|k| k == "arrow");
            w.shoot(arrow, three("from"), three("motion"));
        }
        other => panic!("unknown action {other}"),
    }
}
