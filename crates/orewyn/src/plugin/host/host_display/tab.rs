//! The tab list functions of `host:display`
//! ([ADR-0362](../../../../../docs/adr/ADR-0362-plugins-control-the-tab-list.md)).

use crate::kernel::{Sender, Worlds};
use crate::model::{TabEntry, Text};
use crate::plugin::contracts::{ContractError, Handle, Value};

use super::{failed, text};

/// The kernel keeps these texts and sends them to every player who joins, so one must
/// never be too long for a packet.
const MAX_TEXT: usize = 32_767;

fn kept(worlds: &Worlds, bytes: &[u8]) -> Result<Text, ContractError> {
    if bytes.len() > MAX_TEXT {
        return Err(failed(format!(
            "a tab list text is at most {MAX_TEXT} bytes, not {}",
            bytes.len()
        )));
    }
    text(worlds, bytes)
}

/// The entry as the SDK writes it: a byte of flags (1 name, 2 order, 4 listed), then the
/// order (four bytes, little-endian), whether it is listed (one byte) and the name, each
/// only with its flag.
fn entry(worlds: &Worlds, bytes: &[u8]) -> Result<TabEntry, ContractError> {
    let short = || failed("a tab list entry is cut short");
    let (&flags, mut rest) = bytes.split_first().ok_or_else(short)?;
    let mut out = TabEntry::default();
    if flags & 2 != 0 {
        let (order, after) = rest.split_first_chunk::<4>().ok_or_else(short)?;
        (out.order, rest) = (Some(i32::from_le_bytes(*order)), after);
    }
    if flags & 4 != 0 {
        let (&listed, after) = rest.split_first().ok_or_else(short)?;
        (out.listed, rest) = (Some(listed != 0), after);
    }
    if flags & 1 != 0 {
        out.name = Some(kept(worlds, rest)?);
    }
    Ok(out)
}

/// Answers the tab list functions whose first argument is a player.
pub(super) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    first: Handle,
    rest: &[Value],
) -> Option<Result<(), ContractError>> {
    let done = match (function, rest) {
        ("tab-header", [Value::Bytes(h), Value::Bytes(f)]) => header(worlds, by, Some(first), h, f),
        ("tab-entry", [Value::Bytes(e)]) => {
            entry(worlds, e).and_then(|e| worlds.tab_entry(by, None, first, e).map_err(failed))
        }
        ("tab-entry-for", [Value::Handle(target), Value::Bytes(e)]) => {
            entry(worlds, e).and_then(|e| {
                let sent = worlds.tab_entry(by, Some(first), *target, e);
                sent.map_err(failed)
            })
        }
        _ => return None,
    };
    Some(done)
}

fn header(
    worlds: &Worlds,
    by: &Sender<'_>,
    viewer: Option<Handle>,
    header: &[u8],
    footer: &[u8],
) -> Result<(), ContractError> {
    let (header, footer) = (kept(worlds, header)?, kept(worlds, footer)?);
    let sent = worlds.tab_header(by, viewer, header, footer);
    sent.map_err(failed)
}

/// `tab-header-all`, which names no player.
pub(super) fn header_all(
    worlds: &Worlds,
    by: &Sender<'_>,
    args: &[Value],
) -> Result<Value, ContractError> {
    let [Value::Bytes(h), Value::Bytes(f)] = args else {
        return Err(ContractError::BadCall(
            "tab-header-all: the arguments do not match the contract".to_owned(),
        ));
    };
    header(worlds, by, None, h, f).map(|()| Value::Unit)
}
