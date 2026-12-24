//! The fake block functions of `host:display`
//! ([ADR i0518](../../../../../docs/adr/i0518-plugins-show-fake-blocks.md)).

use crate::kernel::{ClientOp, FakeChange, Sender, Worlds};
use crate::model::{Fake, FakeSign, PlayerCommand, SignSide};
use crate::plugin::contracts::{ContractError, Handle, Value};

use super::{failed, texts};
use crate::plugin::host::host_blocks::ints;

/// The dye colours of a sign, in the order of the vanilla dye IDs.
const DYES: [&str; 16] = [
    "white",
    "orange",
    "magenta",
    "light_blue",
    "yellow",
    "lime",
    "pink",
    "gray",
    "light_gray",
    "cyan",
    "purple",
    "blue",
    "brown",
    "green",
    "red",
    "black",
];

/// The longest line of a sign, which the client has to read again with each chunk.
const MAX_LINE: usize = 1024;

/// The positions that a packet can name: 26 bits across and 12 up.
fn in_reach([x, y, z]: [i32; 3]) -> Result<[i32; 3], ContractError> {
    const ACROSS: std::ops::Range<i32> = -(1 << 25)..(1 << 25);
    if ACROSS.contains(&x) && ACROSS.contains(&z) && (-2048..2048).contains(&y) {
        return Ok([x, y, z]);
    }
    Err(failed(format!("{x} {y} {z} is outside the world")))
}

/// A position and a block state that exists: a position or an ID that no packet can
/// name would end the client's connection.
fn block(worlds: &Worlds, [x, y, z, state]: [i32; 4]) -> Result<([i32; 3], u32), ContractError> {
    let state = state.cast_unsigned();
    worlds.state_name(state).map_err(failed)?;
    Ok((in_reach([x, y, z])?, state))
}

fn blocks(worlds: &Worlds, bytes: &[u8]) -> Result<FakeChange, ContractError> {
    let fakes = ints::<4>(bytes)?
        .into_iter()
        .map(|b| block(worlds, b).map(|(pos, state)| (pos, Fake { state, sign: None })))
        .collect::<Result<_, _>>()?;
    Ok(FakeChange::Set(fakes))
}

/// A side as the SDK writes it: a byte that is 1 for glowing letters, the dye ID, then
/// four lines, each a four-byte length and a text.
fn side(worlds: &Worlds, bytes: &[u8]) -> Result<SignSide, ContractError> {
    let [glowing, dye, lines @ ..] = bytes else {
        return Err(failed("a sign side is cut short"));
    };
    let color = DYES
        .get(usize::from(*dye))
        .ok_or_else(|| failed(format!("no dye colour {dye}")))?;
    let lines: [_; 4] = texts(worlds, lines, MAX_LINE)?
        .try_into()
        .map_err(|_| failed("a sign side has four lines"))?;
    Ok(SignSide {
        lines,
        color: (*color).to_owned(),
        glowing: *glowing != 0,
    })
}

/// Whether the state is a sign, and whether a hanging one.
fn hanging(worlds: &Worlds, state: u32) -> Result<bool, ContractError> {
    let name = worlds.state_name(state).map_err(failed)?;
    let block = name.split_once('[').map_or(name.as_str(), |(b, _)| b);
    if !block.ends_with("_sign") {
        return Err(failed(format!("`{block}` is no sign")));
    }
    Ok(block.ends_with("hanging_sign"))
}

fn sign(
    worlds: &Worlds,
    at: &[u8],
    front: &[u8],
    back: &[u8],
) -> Result<FakeChange, ContractError> {
    let [at] = ints::<4>(at)?[..] else {
        return Err(failed("a sign is at one position"));
    };
    let (pos, state) = block(worlds, at)?;
    let sign = FakeSign {
        hanging: hanging(worlds, state)?,
        sides: [side(worlds, front)?, side(worlds, back)?],
    };
    let fake = Fake {
        state,
        sign: Some(Box::new(sign)),
    };
    Ok(FakeChange::Set(vec![(pos, fake)]))
}

/// The client's ID of a plugin's crack at a position: negative, so that it is no entity's,
/// and its own for each plugin and position, so that two cracks do not replace each other.
fn crack_id(by: &Sender<'_>, pos: [i32; 3]) -> i32 {
    let mut key = by.plugin.as_bytes().to_vec();
    key.extend(pos.iter().flat_map(|v| v.to_le_bytes()));
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a hash of 31 bits is enough"
    )]
    let low = crate::model::hash_bytes(&key) as u32 >> 1;
    !low.cast_signed()
}

fn crack(by: &Sender<'_>, at: &[u8], stage: u8) -> Result<PlayerCommand, ContractError> {
    let [pos] = ints::<3>(at)?[..] else {
        return Err(failed("a crack is at one position"));
    };
    let pos = in_reach(pos)?;
    Ok(PlayerCommand::Crack {
        id: crack_id(by, pos),
        pos,
        stage,
    })
}

/// Answers the fake block functions, whose first argument is a player.
pub(super) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    player: Handle,
    rest: &[Value],
) -> Option<Result<(), ContractError>> {
    let change = match (function, rest) {
        ("fake-blocks", [Value::Bytes(b)]) => blocks(worlds, b),
        ("fake-sign", [Value::Bytes(at), Value::Bytes(front), Value::Bytes(back)]) => {
            sign(worlds, at, front, back)
        }
        ("clear-fake-blocks", [Value::Bytes(b)]) => ints::<3>(b).map(FakeChange::Clear),
        ("clear-all-fake-blocks", []) => Ok(FakeChange::ClearAll),
        ("block-crack", [Value::Bytes(at), Value::U8(stage)]) => {
            return Some(crack(by, at, *stage).and_then(|command| {
                let shown = worlds.client_op(by, player, ClientOp::Show(command));
                shown.map_err(failed)
            }));
        }
        _ => return None,
    };
    Some(change.and_then(|c| worlds.fake(by, player, c).map_err(failed)))
}
