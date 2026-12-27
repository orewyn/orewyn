//! `waypoint`: lists and changes the waypoints of the sender's world, with vanilla's messages.

use std::collections::BTreeSet;

use crate::model::command::Invocation;
use crate::model::{DEFAULT_WAYPOINT_STYLE, WaypointIcon};

use super::Source;
use crate::kernel::tick::State;

/// The team colors, in the order of the syntax.
const COLORS: [(&str, u32); 16] = [
    ("black", 0x00_0000),
    ("dark_blue", 0x00_00aa),
    ("dark_green", 0x00_aa00),
    ("dark_aqua", 0x00_aaaa),
    ("dark_red", 0xaa_0000),
    ("dark_purple", 0xaa_00aa),
    ("gold", 0xff_aa00),
    ("gray", 0xaa_aaaa),
    ("dark_gray", 0x55_5555),
    ("blue", 0x55_55ff),
    ("green", 0x55_ff55),
    ("aqua", 0x55_ffff),
    ("red", 0xff_5555),
    ("light_purple", 0xff_55ff),
    ("yellow", 0xff_ff55),
    ("white", 0xff_ffff),
];

/// Vanilla's hex colour: three or six digits, without `#`.
fn hex(word: &str) -> Result<u32, String> {
    let value = u32::from_str_radix(word, 16)
        .ok()
        .filter(|_| word.bytes().all(|b| b.is_ascii_hexdigit()));
    match (word.len(), value) {
        (6, Some(v)) => Ok(v),
        // Each digit counts twice.
        (3, Some(v)) => Ok(((v & 0xf00) << 8 | (v & 0x0f0) << 4 | (v & 0x00f)) * 17),
        _ => Err(format!("Invalid hex color code '{word}'")),
    }
}

/// The icon after a change, and what the sender is told.
fn changed(icon: &mut WaypointIcon, i: &Invocation) -> Result<String, String> {
    match i.syntax {
        1 => {
            let name = i.arg("color");
            icon.color = COLORS.iter().find(|c| c.0 == name).map(|c| c.1);
            Ok(format!("Waypoint color is now {name}"))
        }
        2 => {
            let color = hex(i.arg("hex"))?;
            icon.color = Some(color);
            Ok(format!("Waypoint color is now {color:06X}"))
        }
        3 => {
            icon.color = None;
            Ok("Reset waypoint color".to_owned())
        }
        syntax => {
            icon.style = if syntax == 4 {
                DEFAULT_WAYPOINT_STYLE.to_owned()
            } else {
                let style = i.arg("style");
                WaypointIcon::style_id(style).ok_or_else(|| format!("Invalid ID '{style}'"))?
            };
            Ok("Waypoint style changed".to_owned())
        }
    }
}

pub(super) fn waypoint(st: &mut State, by: &Source, i: &Invocation) {
    if i.syntax == 0 {
        return list(st, by);
    }
    let found = st.targets(by, i.arg("waypoint"));
    let [player] = found[..] else {
        if !found.is_empty() {
            st.reply(by, "Only one player is allowed");
        }
        return;
    };
    let mut icon = st.waypoint_icon(player);
    let message = match changed(&mut icon, i) {
        Ok(done) => {
            st.set_waypoint_icon(player, icon);
            done
        }
        Err(why) => why,
    };
    st.say_to(by, &message);
}

fn list(st: &mut State, by: &Source) {
    let world = by.world.clone();
    let beacons = st.waypoints_of(&world);
    let told: BTreeSet<_> = st.named_players(by.player).collect();
    let listed = beacons.into_iter().filter(|p| told.contains(p));
    let mut names: Vec<String> = listed.map(|p| st.player_name(p)).collect();
    names.sort();
    let message = if names.is_empty() {
        format!("No waypoints in {world}")
    } else {
        let count = names.len();
        format!("{count} waypoint(s) in {world}: {}", names.join(", "))
    };
    st.say_to(by, &message);
}
