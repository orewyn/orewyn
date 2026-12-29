//! The recorded ticks of a crash report.

use std::net::Ipv4Addr;

use orewyn_shared::world::http::Request;

use super::addresses::anonymise_bans;
use super::{SECRET, cluster, config, folder, text};
use crate::kernel::replay::TickRecord;
use crate::model::{Acted, ClientAction, ConnectionInfo, Input, ManagementCall};

/// Headers of a recorded HTTP request whose value stays. Any other one can
/// hold a secret under a name of its own, such as `x-api-key`.
const PLAIN: [&str; 5] = [
    "accept",
    "content-length",
    "content-type",
    "host",
    "user-agent",
];

/// Hides what a recorded tick holds about players' addresses and secrets. The
/// digest stays, so a replay differs only where a plugin used what is hidden.
pub fn replay(tick: &mut TickRecord) {
    tick.inputs.iter_mut().for_each(hide_input);
    for reload in &mut tick.reload {
        if let Some(c) = &mut reload.config {
            *c = config(c);
        }
    }
    for line in tick.outputs.iter_mut().flatten() {
        *line = text(line);
    }
}

fn hide_input(input: &mut Input) {
    let connection = match input {
        Input::Joined { connection, .. } => connection,
        Input::Login(request) => &mut request.connection,
        Input::Status(request) => &mut request.connection,
        // Lines that people typed, such as `ban-ip`.
        Input::Console(line) | Input::Rcon(line) => {
            *line = text(line);
            return;
        }
        Input::Said(said) => {
            cluster::redact(said);
            return;
        }
        Input::Acted(acted) => {
            hide_line(acted);
            return;
        }
        Input::Taken { inputs, .. } => {
            inputs.iter_mut().for_each(hide_input);
            return;
        }
        // Bans of the management protocol name addresses.
        Input::Management(ManagementCall::IpBans(call)) => {
            anonymise_bans(call);
            return;
        }
        Input::Folder(change) => {
            folder::hide(change);
            return;
        }
        Input::Http(request) => {
            hide_request(request);
            return;
        }
        _ => return,
    };
    anonymise(connection);
}

fn anonymise(connection: &mut ConnectionInfo) {
    connection.remote_ip = Ipv4Addr::UNSPECIFIED.into();
    // Proxies that forward addresses put them in the host name.
    connection.host = text(&connection.host);
}

/// Hides what an HTTP client sent. The instance cannot know the secrets in
/// it, so only the prefix that names the plugin stays of the path, and nothing
/// of the query and the body
/// ([ADR-0623](../../../../docs/adr/ADR-0623-a-crash-replay-drops-http-data.md)).
fn hide_request(request: &mut Request) {
    // The slash after `/<namespace>/<name>`.
    if let Some((end, _)) = request.path.match_indices('/').nth(2)
        && end + 1 < request.path.len()
    {
        request.path.truncate(end + 1);
        request.path.push_str(SECRET);
    }
    if !request.query.is_empty() {
        SECRET.clone_into(&mut request.query);
    }
    if !request.body.is_empty() {
        request.body = SECRET.into();
    }
    for (name, value) in &mut request.headers {
        if PLAIN.contains(&name.as_str()) {
            // A proxy or a browser can name an address here.
            *value = text(value);
        } else {
            SECRET.clone_into(value);
        }
    }
}

/// Hides what a player typed.
fn hide_line(acted: &mut Acted) {
    if let ClientAction::Chat(said) = &mut acted.action {
        said.text = text(&said.text);
        // A signature covers the text.
        said.signed = None;
    }
    if let ClientAction::Command(typed) = &mut acted.action {
        typed.line = text(&typed.line);
        // The message and its signature would show the line.
        typed.said = None;
    }
    if let ClientAction::Suggest { line, .. } = &mut acted.action {
        *line = text(line);
    }
}
