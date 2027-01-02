//! The text of what a player saw, for the observation log.

use std::collections::BTreeMap;

mod board;

use crate::tools::testclient::Dropped;
use crate::tools::testclient::PackShown;
use crate::tools::testclient::{Seen, ShownItem};

mod blocks;
pub(super) mod map;
mod shown;
pub(crate) use blocks::block_text;
use shown::{abilities, boss_bar, dialog};

/// The name of each item ID.
pub type ItemNames = BTreeMap<i32, String>;

/// `slot name xcount "shown name" ["lore"]`, one item a line.
fn menu_items(shown: &[ShownItem], items: &ItemNames) -> String {
    shown
        .iter()
        .map(|i| {
            let item = items.get(&i.item).map_or("unknown", String::as_str);
            let name = i.name.as_deref().unwrap_or_default();
            format!("{} {item} x{} {name} {:?}", i.slot, i.count, i.lore)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn payload(channel: &str, data: &[u8]) -> String {
    format!("{channel} {}", String::from_utf8_lossy(data))
}

/// What the client is sent to keep or to act on.
fn sent(seen: Seen) -> (&'static str, String) {
    match seen {
        Seen::Payload(channel, data) => ("payload", payload(&channel, &data)),
        Seen::Cookie(key, data) => ("cookie", payload(&key, &data)),
        Seen::Transfer(host, port) => ("transfer", format!("{host}:{port}")),
        Seen::Book(b) => ("recipe-book", format!("{b:?}")),
        other => ("screen", format!("{other:?}")),
    }
}

/// What menus, inventory and container screens show.
fn screen(seen: Seen, items: &ItemNames) -> (&'static str, String) {
    match seen {
        Seen::Advancements { toasts, obtained } => {
            ("advancements", format!("{toasts:?} {obtained:?}"))
        }
        Seen::Statistics(s) => ("statistics", format!("{s:?}")),
        Seen::MenuOpened(rows, title) => ("menu", format!("{rows} {title}")),
        Seen::MenuScreenOpened(screen, title) => ("menu-screen", format!("{screen} {title}")),
        Seen::MenuItems(shown) => ("menu-items", menu_items(&shown, items)),
        Seen::MenuClosed => ("menu-closed", String::new()),
        Seen::Dialog(d) => ("dialog", dialog(&d)),
        Seen::RegistryDialog(id) => ("dialog", id.to_string()),
        Seen::DialogCleared => ("dialog-cleared", String::new()),
        Seen::WrittenBook(pages) => ("book", pages.join("\n")),
        Seen::ScreenOpened(window, menu, _) => ("screen", format!("{window} {menu}")),
        Seen::Screen(s) => ("inventory", format!("{} {:?}", s.window, s.slots)),
        Seen::ScreenData(property, value) => ("screen-data", format!("{property} {value}")),
        Seen::HeldSlot(slot) => ("held-slot", slot.to_string()),
        Seen::Experience { level, total, .. } => ("experience", format!("{level} {total}")),
        other => ("screen", format!("{other:?}")),
    }
}

/// What players hear and see of a change to a block.
fn effect(seen: &Seen) -> (&'static str, String) {
    match seen {
        Seen::LevelEvent(event, (x, y, z), data, _) => {
            ("level-event", format!("{event} {data} at {x},{y},{z}"))
        }
        Seen::Sound(id, (x, y, z), volume, pitch, _) => (
            "sound",
            format!("{id} at {x:.1},{y:.1},{z:.1} {volume:.2} {pitch:.2}"),
        ),
        Seen::BlockEvent((x, y, z), action, param, _) => {
            ("block-event", format!("{action} {param} at {x},{y},{z}"))
        }
        Seen::Particles(name, (x, y, z), _, count, ..) => (
            "particles",
            // A count of 0 is one particle with a velocity.
            format!("{} {name} at {x:.1},{y:.1},{z:.1}", (*count).max(1)),
        ),
        Seen::Title {
            title, subtitle, ..
        } => ("title", format!("{title} / {subtitle}")),
        Seen::PlayedSound {
            name,
            category,
            at: (x, y, z),
            volume,
            pitch,
            ..
        } => (
            "sound",
            format!("{name} {category} at {x:.1},{y:.1},{z:.1} {volume:.2} {pitch:.2}"),
        ),
        // The entity's ID depends on the order of joins, so it is left out.
        Seen::EntitySound {
            name,
            category,
            volume,
            pitch,
            ..
        } => (
            "sound",
            format!("{name} {category} from an entity {volume:.2} {pitch:.2}"),
        ),
        Seen::SoundStopped(name, category) => {
            let or_all = |v: &Option<String>| v.clone().unwrap_or_else(|| "all".to_owned());
            let (name, category) = (or_all(name), or_all(category));
            ("sound-stopped", format!("{name} {category}"))
        }
        Seen::Weather(event, level) => ("weather", format!("{event} {level}")),
        Seen::Teleport {
            position, rotation, ..
        } => (
            "teleport",
            format!(
                "{:.1},{:.1},{:.1} looking {:.1},{:.1}",
                position.0, position.1, position.2, rotation.0, rotation.1
            ),
        ),
        other => ("sound", format!("{other:?}")),
    }
}

fn pack(url: &str, required: bool) -> String {
    let required = if required { " required" } else { "" };
    format!("{url}{required}")
}

#[allow(clippy::too_many_lines, reason = "one arm a variant")]
pub(crate) fn describe(seen: Seen, items: &ItemNames) -> (&'static str, String) {
    match seen {
        s @ (Seen::LevelEvent(..)
        | Seen::Sound(..)
        | Seen::PlayedSound { .. }
        | Seen::EntitySound { .. }
        | Seen::SoundStopped(..)
        | Seen::BlockEvent(..)
        | Seen::Particles(..)
        | Seen::Weather(..)
        | Seen::Teleport { .. }
        | Seen::Title { .. }) => effect(&s),
        s @ (Seen::MenuOpened(..)
        | Seen::MenuScreenOpened(..)
        | Seen::MenuItems(_)
        | Seen::MenuClosed
        | Seen::Dialog(_)
        | Seen::RegistryDialog(_)
        | Seen::DialogCleared
        | Seen::ScreenOpened(..)
        | Seen::MountScreenOpened(..)
        | Seen::Screen(_)
        | Seen::ScreenData(..)
        | Seen::HeldSlot(_)
        | Seen::Statistics(_)
        | Seen::Advancements { .. }
        | Seen::Attributes(_)
        | Seen::Experience { .. }
        | Seen::WrittenBook(_)) => screen(s, items),
        Seen::Message(t) => ("message", t),
        Seen::LowDiskSpace => ("low-disk-space", String::new()),
        Seen::SignEditor(pos, front) => ("sign-editor", format!("{pos:?} front={front}")),
        Seen::ActionBar(t) => ("action-bar", t),
        Seen::TitlesCleared(reset) => ("titles-cleared", format!("reset={reset}")),
        Seen::BossBar {
            name,
            progress,
            color,
        } => ("boss-bar", format!("{name} {progress:.2} {color}")),
        s @ (Seen::BossBarName(_) | Seen::BossBarProgress(_) | Seen::BossBarRemoved) => boss_bar(s),
        s @ (Seen::Sidebar(_)
        | Seen::SidebarLine(..)
        | Seen::SidebarLineRemoved
        | Seen::SidebarRemoved
        | Seen::SidebarScoredLine(..)
        | Seen::BelowName(_)
        | Seen::BelowNameRemoved
        | Seen::ListScores
        | Seen::ListScoresRemoved
        | Seen::Score(..)
        | Seen::ScoreRemoved(..)
        | Seen::Scoreboard(_)
        | Seen::Team { .. }
        | Seen::TeamJoined(..)
        | Seen::TeamLeft(..)
        | Seen::TeamRemoved(_)) => board::describe(s),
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
        Seen::ServerLinks(links) => {
            let links = links.iter().map(|(label, url)| format!("{label} {url}"));
            ("server-links", links.collect::<Vec<_>>().join(", "))
        }
        Seen::ChatWords(words) => ("chat-words", words.join(" ")),
        // Without the pack's ID, which a scenario does not choose.
        Seen::Pack(PackShown::Push { url, required, .. }) => {
            ("resource-pack", pack(&url, required))
        }
        Seen::Pack(PackShown::Pop(_)) => ("resource-pack-removed", String::new()),
        // Only a proxy moves a player, and a scenario runs one instance.
        Seen::Reconfigure => ("reconfigure", String::new()),
        // `heard` leaves these out of the observations.
        Seen::Waypoint(_) => ("waypoint", String::new()),
        Seen::MapData(m) => ("map-data", map::data(&m)),
        Seen::PostEffects(effects) => ("post-effects", effects.join(",")),
        // Without entity IDs, which differ between scopes.
        Seen::Dropped(Dropped::Item(_, stack)) => (
            "item-entity",
            format!("{} of item {}", stack.count, stack.item),
        ),
        Seen::Dropped(Dropped::Taken(_, _, amount)) => ("collected", amount.to_string()),
        // A plugin's ping; the client loop takes the harness's tick marks.
        Seen::Suggestions(_, _, words) => ("suggestions", words.join(",")),
        Seen::Ping(n) => ("ping", n.to_string()),
        Seen::Tags(names) => ("tags", names.join(",")),
        Seen::TestStatus(status, _) => ("test-status", status),
        s @ (Seen::Payload(..) | Seen::Cookie(..) | Seen::Transfer(..) | Seen::Book(_)) => sent(s),
        Seen::BlockAck(n) => ("block-ack", n.to_string()),
        Seen::GameMode(m) => ("game-mode", m.to_string()),
        Seen::LimitedCrafting(on) => ("limited-crafting", on.to_string()),
        // Without the entity ID, which differs between scopes.
        Seen::Camera(_) => ("camera", String::new()),
        s @ Seen::Abilities { .. } => abilities(&s),
    }
}
