//! What a packet and a block show, as the text of an observation.

use loam_testclient::Seen;
use loam_world::BlockRegistry;

pub fn describe(seen: Seen) -> (&'static str, String) {
    match seen {
        // A plugin's ping; the client loop takes the harness's tick marks.
        Seen::Ping(id) => ("ping", id.to_string()),
        Seen::Message(t) => ("message", t),
        Seen::ActionBar(t) => ("action-bar", t),
        Seen::BossBar {
            name,
            progress,
            color,
        } => ("boss-bar", format!("{name} {progress:.2} {color}")),
        Seen::BossBarName(n) => ("boss-bar-name", n),
        Seen::BossBarProgress(p) => ("boss-bar-progress", format!("{p:.2}")),
        Seen::BossBarRemoved => ("boss-bar-removed", String::new()),
        Seen::Sidebar(t) => ("sidebar", t),
        Seen::SidebarLine(t, score) => ("sidebar-line", format!("{score} {t}")),
        Seen::SidebarLineRemoved => ("sidebar-line-removed", String::new()),
        Seen::SidebarRemoved => ("sidebar-removed", String::new()),
        Seen::Team {
            prefix,
            suffix,
            color,
            members,
            ..
        } => (
            "team",
            format!(
                "{prefix}|{suffix} {} {}",
                color.unwrap_or_default(),
                members.join(",")
            ),
        ),
        Seen::TeamJoined(_, names) => ("team-joined", names.join(",")),
        Seen::TeamLeft(_, names) => ("team-left", names.join(",")),
        Seen::TeamRemoved(_) => ("team-removed", String::new()),
        Seen::Particles(name, (x, y, z), _, count) => (
            "particles",
            format!("{count} {name} at {x:.1},{y:.1},{z:.1}"),
        ),
        Seen::Title {
            title, subtitle, ..
        } => ("title", format!("{title} / {subtitle}")),
        Seen::Respawn {
            dimension,
            position,
            ..
        } => (
            "respawn",
            format!(
                "{dimension} at {:.1},{:.1},{:.1}",
                position.0, position.1, position.2
            ),
        ),
        Seen::Disconnected(r) => ("disconnected", r),
        Seen::Teleport {
            position, rotation, ..
        } => (
            "teleport",
            format!(
                "{:.1},{:.1},{:.1} looking {:.1},{:.1}",
                position.0, position.1, position.2, rotation.0, rotation.1
            ),
        ),
        Seen::BlockAck(n) => ("block-ack", n.to_string()),
        Seen::GameMode(m) => ("game-mode", m.to_string()),
        Seen::Abilities {
            may_fly,
            flying,
            instabuild,
            fly_speed,
        } => (
            "abilities",
            format!(
                "may-fly {may_fly}, flying {flying}, instabuild {instabuild}, fly-speed {fly_speed}"
            ),
        ),
    }
}

/// The text of a block state: `name[k=v,...]`.
pub fn block_text(blocks: &BlockRegistry, id: u32) -> String {
    let name = blocks.block_name(id).unwrap_or("unknown");
    match blocks.state(id) {
        Some(s) if !s.properties.is_empty() => {
            let props: Vec<String> = s
                .properties
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect();
            format!("{name}[{}]", props.join(","))
        }
        _ => name.to_owned(),
    }
}
