//! The host calls about many players at once: `add-statistics`, `stances` and `beds`
//! ([ADR-4074](../../../docs/adr/ADR-4074-one-host-call-for-many-players.md)). Each does for
//! every entry what the call about one player does.

use crate::kernel::{ClientOp, Sender, Worlds};
use crate::model::statistics::StatType;
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_players;
use crate::plugin::host::host_progress::statistic;

/// The most entries that one call takes.
const MAX: usize = 65536;

/// Answers a call about many players; the other calls that name no player go on to
/// [`host_players::moderate`].
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    contract: &str,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    match (contract, function, args) {
        ("host:progress/write", "add-statistics", [Value::Bytes(changes)]) => {
            add_statistics(worlds, by, changes)
        }
        ("host:clients/read", "stances", [Value::Bytes(players)]) => stances(worlds, players),
        ("host:players/state", "beds", [Value::Bytes(players)]) => beds(worlds, players),
        _ => host_players::moderate(worlds, by, contract, function, args),
    }
}

/// One entry of `add-statistics`.
struct Change<'a> {
    player: Handle,
    kind: u8,
    key: &'a [u8],
    amount: i32,
}

/// The entry at the start of `rest`, which moves past it.
fn next<'a>(rest: &mut &'a [u8]) -> Option<Change<'a>> {
    let (player, after) = rest.split_first_chunk::<8>()?;
    let (&[kind, low, high], after) = after.split_first_chunk::<3>()?;
    let (key, after) = after.split_at_checked(usize::from(u16::from_le_bytes([low, high])))?;
    let (amount, after) = after.split_first_chunk::<4>()?;
    *rest = after;
    Some(Change {
        player: Handle::from_bytes(*player),
        kind,
        key,
        amount: i32::from_le_bytes(*amount),
    })
}

fn add_statistics(
    worlds: &Worlds,
    by: &Sender<'_>,
    mut rest: &[u8],
) -> Result<Value, ContractError> {
    // All of the list is read first: a broken one changes nothing.
    let mut changes = Vec::new();
    while !rest.is_empty() {
        if changes.len() == MAX {
            return Err(failed(format!("at most {MAX} changes in one call")));
        }
        changes.push(next(&mut rest).ok_or_else(|| failed("the list of changes is cut off"))?);
    }
    let mut first = None;
    for (index, change) in changes.iter().enumerate() {
        if let Err(why) = add_one(worlds, by, change) {
            first.get_or_insert((index, why));
        }
    }
    match first {
        None => Ok(Value::Unit),
        Some((index, why)) => Err(failed(format!("change {index}: {why}"))),
    }
}

fn add_one(worlds: &Worlds, by: &Sender<'_>, change: &Change<'_>) -> Result<(), ContractError> {
    let kind = StatType::ALL.get(usize::from(change.kind));
    let kind = kind.ok_or_else(|| failed("no such kind of statistic"))?;
    let key =
        core::str::from_utf8(change.key).map_err(|e| failed(format!("a key is UTF-8: {e}")))?;
    let (kind, key) = statistic(worlds, kind.name(), key)?;
    let op = ClientOp::Statistic {
        kind,
        key,
        value: change.amount,
        add: true,
    };
    worlds.client_op(by, change.player, op).map_err(failed)
}

/// The player handles of `bytes`.
fn handles(bytes: &[u8]) -> Result<impl ExactSizeIterator<Item = Handle> + '_, ContractError> {
    let (handles, rest) = bytes.as_chunks::<8>();
    if !rest.is_empty() {
        return Err(failed("player handles are 8 bytes each"));
    }
    if handles.len() > MAX {
        return Err(failed(format!("at most {MAX} players in one call")));
    }
    Ok(handles.iter().map(|&h| Handle::from_bytes(h)))
}

fn stances(worlds: &Worlds, players: &[u8]) -> Result<Value, ContractError> {
    let stances = handles(players)?.map(|player| {
        worlds
            .with_client(player, |row| {
                let s = row.stance;
                let using_item = s.hand.is_some();
                [s.sneaking, s.sprinting, s.swimming, s.gliding, using_item]
                    .into_iter()
                    .rev()
                    .fold(0u8, |bits, set| (bits << 1) | u8::from(set))
            })
            .map_err(failed)
    });
    Ok(Value::Bytes(stances.collect::<Result<_, _>>()?))
}

fn beds(worlds: &Worlds, players: &[u8]) -> Result<Value, ContractError> {
    let players = handles(players)?;
    let mut out = Vec::with_capacity(players.len() * 13);
    for player in players {
        let bed = worlds
            .with_client(player, |row| row.stance.sleeping)
            .map_err(failed)?;
        out.push(u8::from(bed.is_some()));
        out.extend(
            bed.unwrap_or_default()
                .into_iter()
                .flat_map(i32::to_le_bytes),
        );
    }
    Ok(Value::Bytes(out))
}
