//! Lines for dialogs, boss bars and abilities.

use crate::tools::testclient::{Seen, ShownDialog};

/// A dialog on one line: title, paragraphs, input keys and buttons. A dialog that is more than a
/// form of buttons that answer also shows its type, settings and actions.
pub(super) fn dialog(d: &ShownDialog) -> String {
    let inputs: Vec<&str> = d.inputs.iter().map(|(key, _)| key.as_str()).collect();
    let mut line = format!(
        "{}|{}|{}|{}",
        d.title,
        d.body.join(","),
        inputs.join(","),
        d.buttons.join(",")
    );
    let plain = d.settings.is_empty() && d.actions.iter().all(|a| a == "answer");
    if d.kind != "multi_action" || !plain {
        let rest = [d.kind.as_str(), &d.settings, &d.actions.join(",")].join("|");
        line = format!("{line}|{rest}");
    }
    line
}

/// What changes of a boss bar show.
pub(super) fn boss_bar(seen: Seen) -> (&'static str, String) {
    match seen {
        Seen::BossBarName(n) => ("boss-bar-name", n),
        Seen::BossBarProgress(p) => ("boss-bar-progress", format!("{p:.2}")),
        _ => ("boss-bar-removed", String::new()),
    }
}

/// What the abilities packet set.
pub(super) fn abilities(seen: &Seen) -> (&'static str, String) {
    let Seen::Abilities {
        may_fly,
        flying,
        instabuild,
        fly_speed,
    } = seen
    else {
        return ("abilities", String::new());
    };
    (
        "abilities",
        format!(
            "may-fly {may_fly}, flying {flying}, instabuild {instabuild}, fly-speed {fly_speed}"
        ),
    )
}
