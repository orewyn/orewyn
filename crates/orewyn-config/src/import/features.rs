//! The properties that turn a feature on: the listeners, the resource pack and
//! the code of conduct.

use std::path::Path;

use super::Draft;

const PORT: std::ops::RangeInclusive<i64> = 1..=65535;

pub(super) fn apply(draft: &mut Draft, server: &Path) {
    query(draft);
    rcon(draft);
    management(draft);
    resource_pack(draft);
    if let Some(link) = draft.take("bug-report-link") {
        if link.starts_with("https://") {
            let key = ["join", "server-links", "bug-report"];
            draft.set("bug-report-link", &key, link);
        } else {
            draft.note("bug-report-link", "a link must be `https`");
        }
    }
    if draft.flag("enable-code-of-conduct") == Some(true) {
        let name = "enable-code-of-conduct";
        draft.set(name, &["join", "enable-code-of-conduct"], true);
        let dir = server.join("codeofconduct").display().to_string();
        draft.set(name, &["join", "code-of-conduct-dir"], dir);
    }
}

fn query(draft: &mut Draft) {
    let port = draft.number("query.port", PORT);
    let on = draft.flag("enable-query") == Some(true);
    if !on && !draft.holds_on(&["query", "enabled"]) {
        return;
    }
    if let Some(port) = port {
        draft.set("query.port", &["query", "port"], port);
    }
    if on {
        draft.set("enable-query", &["query", "enabled"], true);
        draft.note(
            "enable-query",
            "carried, but Query listens on localhost only; set `query.bind` to open it",
        );
    }
}

fn rcon(draft: &mut Draft) {
    let port = draft.number("rcon.port", PORT);
    let password = draft.take("rcon.password").unwrap_or_default();
    let on = draft.flag("enable-rcon") == Some(true);
    if !on && !draft.holds_on(&["rcon", "enabled"]) {
        return;
    }
    if password.len() < 8 && !draft.holds(&["rcon", "password"]) {
        if on {
            let why = "RCON stays off: `rcon.password` needs at least 8 characters";
            draft.note("enable-rcon", why);
        }
        return;
    }
    if !password.is_empty() {
        draft.set("rcon.password", &["rcon", "password"], password);
    }
    if let Some(port) = port {
        draft.set("rcon.port", &["rcon", "port"], port);
    }
    if on {
        draft.set("enable-rcon", &["rcon", "enabled"], true);
        draft.note(
            "enable-rcon",
            "carried, but RCON listens on localhost only; set `rcon.bind` to open it",
        );
    }
}

/// The keys of the management protocol, after `management-server-`.
const MANAGEMENT: [&str; 9] = [
    "allowed-origins",
    "enabled",
    "host",
    "port",
    "secret",
    "tls-enabled",
    "tls-keystore",
    "tls-keystore-password",
    "status-heartbeat-interval",
];

fn management(draft: &mut Draft) {
    let [
        origins,
        enabled,
        host,
        port,
        secret,
        tls,
        keystore,
        password,
        heartbeat,
    ] = MANAGEMENT.map(|key| {
        let name = match key {
            "status-heartbeat-interval" => key.to_owned(),
            _ => format!("management-server-{key}"),
        };
        draft.take(&name)
    });
    let on = enabled.as_deref() == Some("true");
    if !on && !draft.holds_on(&["management", "enabled"]) {
        return;
    }
    let plain = tls.as_deref() == Some("false");
    // The config file of a start can name the PEM files, or turn TLS off.
    let held =
        draft.holds(&["management", "tls"]) || draft.holds(&["management", "tls-certificate"]);
    if !plain && !held {
        keystore_is_not_read(draft, keystore, password);
        return;
    }
    if on {
        let name = "management-server-enabled";
        draft.set(name, &["management", "enabled"], true);
    }
    if plain {
        let name = "management-server-tls-enabled";
        draft.set(name, &["management", "tls"], false);
    }
    if plain && host.is_some_and(|h| h != "localhost" && h != "127.0.0.1") {
        draft.note(
            "management-server-host",
            "without TLS the management protocol listens on localhost only; \
             set `management.bind` to open it",
        );
    }
    if let Some(secret) = secret {
        let name = "management-server-secret";
        draft.set(name, &["management", "secret"], secret);
    }
    if let Some(origins) = origins {
        let list: Vec<&str> = origins.split(',').map(str::trim).collect();
        let name = "management-server-allowed-origins";
        draft.set(name, &["management", "allowed-origins"], list);
    }
    if let Some(seconds) = heartbeat.and_then(|h| h.parse::<u32>().ok()) {
        draft.set(
            "status-heartbeat-interval",
            &["management", "status-heartbeat-interval"],
            i64::from(seconds),
        );
    }
    match port.and_then(|p| p.parse::<u16>().ok()).filter(|p| *p > 0) {
        Some(port) => {
            let name = "management-server-port";
            draft.set(name, &["management", "port"], i64::from(port));
        }
        None => draft.note(
            "management-server-port",
            "vanilla picks a random port for 0; Orewyn listens on 25585",
        ),
    }
}

/// Says why the management protocol of a server with TLS stays off.
fn keystore_is_not_read(draft: &mut Draft, keystore: Option<String>, password: Option<String>) {
    let why = "the management protocol stays off: Orewyn reads PEM files, not a \
               keystore; set `management.tls-certificate` and `management.tls-key`";
    draft.note("management-server-enabled", why);
    for (name, value) in [
        ("tls-keystore", keystore),
        ("tls-keystore-password", password),
    ] {
        if value.is_some() {
            draft.note(&format!("management-server-{name}"), why);
        }
    }
}

fn resource_pack(draft: &mut Draft) {
    let url = draft.take("resource-pack");
    let sha1 = draft.take("resource-pack-sha1");
    let id = draft.take("resource-pack-id");
    let prompt = draft.take("resource-pack-prompt");
    let required = draft.flag("require-resource-pack") == Some(true);
    let Some(url) = url else { return };
    let Some(sha1) = sha1.filter(|_| url.starts_with("https://")) else {
        let why = "no pack is offered: Orewyn needs an `https` URL and `resource-pack-sha1`";
        draft.note("resource-pack", why);
        return;
    };
    for (name, key, value) in [
        ("resource-pack", "url", Some(url)),
        ("resource-pack-sha1", "sha1", Some(sha1)),
        ("resource-pack-id", "id", id),
    ] {
        if let Some(value) = value {
            draft.set(name, &["join", "resource-pack", key], value);
        }
    }
    if required {
        let key = ["join", "resource-pack", "required"];
        draft.set("require-resource-pack", &key, true);
    }
    if let Some(prompt) = prompt {
        if prompt.starts_with(['{', '[', '"']) {
            let why = "Orewyn takes plain text; write it to `join.resource-pack.prompt`";
            draft.note("resource-pack-prompt", why);
        } else {
            let key = ["join", "resource-pack", "prompt"];
            draft.set("resource-pack-prompt", &key, prompt);
        }
    }
}
