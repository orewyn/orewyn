//! `kick`, `ban`, `ban-ip`, `banlist`, `pardon` and `pardon-ip`.

use std::net::IpAddr;

use crate::model::Text;
use crate::model::access::BanBy;
use crate::model::command::{ArgKind, Invocation};

use super::Source;
use super::lookup::Away;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::ClientOp;

/// Vanilla's reason when none is given.
pub(crate) const REASON: &str = "Banned by an operator.";

fn reason<'a>(i: &'a Invocation, otherwise: &'a str) -> &'a str {
    Some(i.arg("reason"))
        .filter(|r| !r.is_empty())
        .unwrap_or(otherwise)
}

fn disconnect(st: &mut State, player: EntityId, why: String) {
    st.apply_client(player, ClientOp::Kick(Text::plain(why)));
}

pub(super) fn kick(st: &mut State, by: &Source, i: &Invocation) {
    let why = reason(i, "Kicked by an operator");
    for p in st.targets(by, i.arg("targets")) {
        let name = st.player_name(p);
        disconnect(st, p, why.to_owned());
        st.success(by, &format!("Kicked {name}: {why}"));
    }
}

/// Bans the players a word means: those online, or one name that is offline.
pub(super) fn ban(st: &mut State, by: &Source, i: &Invocation) {
    let word = i.arg("targets");
    let (why, source) = (reason(i, REASON), st.source_name(by));
    let online = match st.find(by, &ArgKind::Players, word) {
        Ok(online) => online,
        Err(why) => return st.reply(by, &why),
    };
    let mut banned: Vec<(uuid::Uuid, String, Option<EntityId>)> = online
        .into_iter()
        .filter_map(|p| Some((st.player_id(p)?, st.player_name(p), Some(p))))
        .collect();
    if banned.is_empty() {
        match st.away(word) {
            Away::Known(id, name) => banned.push((id, name, None)),
            Away::Asked => return,
            Away::Refused(why) => return st.reply(by, &why),
        }
    }
    for (id, name, player) in banned {
        let by_whom = BanBy {
            source: &source,
            reason: why,
        };
        st.commands.access.ban(id, &name, by_whom);
        if let Some(p) = player {
            disconnect(st, p, format!("You are banned from this server: {why}"));
        }
        st.success(by, &format!("Banned {name}: {why}"));
    }
}

/// The address that a player connected from.
fn address(st: &State, player: EntityId) -> Option<IpAddr> {
    st.addresses.get(&player).copied()
}

pub(super) fn ban_ip(st: &mut State, by: &Source, i: &Invocation) {
    let word = i.arg("target");
    let found = word.parse().ok().or_else(|| {
        let found = st.find(by, &ArgKind::Players, word).ok()?;
        let p = found.first().copied()?;
        address(st, p)
    });
    let Some(ip) = found else {
        return st.reply(by, "Not an address or a player online");
    };
    let (why, source) = (reason(i, REASON), st.source_name(by));
    let by_whom = BanBy {
        source: &source,
        reason: why,
    };
    st.commands.access.ban_address(ip, by_whom);
    let there: Vec<EntityId> = st
        .players
        .values()
        .copied()
        .filter(|p| address(st, *p) == Some(ip))
        .collect();
    for p in there {
        disconnect(st, p, format!("Your IP address is banned: {why}"));
    }
    st.success(by, &format!("Banned IP {ip}: {why}"));
}

pub(super) fn banlist(st: &mut State, by: &Source, i: &Invocation) {
    let (players, ips) = st.commands.access.bans();
    let list = match i.arg("list") {
        "players" => players,
        "ips" => ips,
        _ => players.into_iter().chain(ips).collect(),
    };
    st.answer(
        by,
        &format!("There are {} bans: {}", list.len(), list.join(", ")),
    );
}

pub(super) fn pardon(st: &mut State, by: &Source, i: &Invocation) {
    let name = i.arg("name");
    if st.commands.access.pardon(name) {
        st.success(by, &format!("Unbanned {name}"));
    } else {
        st.reply(by, "Nothing changed. The player isn't banned");
    }
}

pub(super) fn pardon_ip(st: &mut State, by: &Source, i: &Invocation) {
    let word = i.arg("address");
    let lifted = word
        .parse()
        .is_ok_and(|ip| st.commands.access.pardon_address(ip));
    if lifted {
        st.success(by, &format!("Unbanned IP {word}"));
    } else {
        st.reply(by, "Nothing changed. That IP isn't banned");
    }
}
