//! The recorded ticks of a crash report.

use std::net::Ipv4Addr;

use super::addresses::anonymise_bans;
use super::{cluster, config, folder, text};
use crate::kernel::replay::TickRecord;
use crate::model::{Acted, ClientAction, ConnectionInfo, Input, ManagementCall};

/// Hides what a recorded tick holds about players' addresses and secrets. The
/// digest stays, so a replay differs only where a plugin used an address.
pub fn replay(tick: &mut TickRecord) {
    for input in &mut tick.inputs {
        let connection = match input {
            Input::Joined { connection, .. } => connection,
            Input::Login(request) => &mut request.connection,
            Input::Status(request) => &mut request.connection,
            // Lines that people typed, such as `ban-ip`.
            Input::Console(line) | Input::Rcon(line) => {
                *line = text(line);
                continue;
            }
            Input::Said(said) => {
                cluster::redact(said);
                continue;
            }
            Input::Acted(acted) => {
                hide_line(acted);
                continue;
            }
            Input::Taken { acts, .. } => {
                acts.iter_mut().for_each(hide_line);
                continue;
            }
            // Bans of the management protocol name addresses.
            Input::Management(ManagementCall::IpBans(call)) => {
                anonymise_bans(call);
                continue;
            }
            Input::Folder(change) => {
                folder::hide(change);
                continue;
            }
            // Proxies name the client in headers.
            Input::Http(request) => {
                for (_, value) in &mut request.headers {
                    *value = text(value);
                }
                continue;
            }
            _ => continue,
        };
        anonymise(connection);
    }
    for reload in &mut tick.reload {
        if let Some(c) = &mut reload.config {
            *c = config(c);
        }
    }
    for line in tick.outputs.iter_mut().flatten() {
        *line = text(line);
    }
}

fn anonymise(connection: &mut ConnectionInfo) {
    connection.remote_ip = Ipv4Addr::UNSPECIFIED.into();
    // Proxies that forward addresses put them in the host name.
    connection.host = text(&connection.host);
}

/// Hides what a player typed.
fn hide_line(acted: &mut Acted) {
    if let ClientAction::Chat(line)
    | ClientAction::Command(line)
    | ClientAction::Suggest { line, .. } = &mut acted.action
    {
        *line = text(line);
    }
}
