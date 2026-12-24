//! What the actions of a case do on a host.

use serde_json::Value;

use super::circuits::{Rig, pos};

pub fn act(w: &mut impl Rig, action: &Value) {
    let kind = action["do"].as_str().unwrap();
    // A summoned cart stands between blocks, so it has no block position.
    if kind == "summon" {
        return w.summon(action);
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
        "cart" => w.cart(at),
        other => panic!("unknown action {other}"),
    }
}
