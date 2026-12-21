//! The host contracts that change worlds: `host:worlds/manage`, `host:blocks/write` and
//! `host:templates/write`.

use loam_contracts::{ContractError, Value};
use loam_kernel::{BlockWrite, CopyRequest, MAX_WRITES, Sender, Worlds};

use crate::host_api::{bad, failed};

fn parse_spawn(text: &str) -> Result<Option<(f64, f64, f64)>, ContractError> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    let n: Vec<f64> = text
        .split_whitespace()
        .filter_map(|p| p.parse::<f64>().ok().filter(|v| v.is_finite()))
        .collect();
    match n.as_slice() {
        [x, y, z] if text.split_whitespace().count() == 3 => Ok(Some((*x, *y, *z))),
        _ => Err(failed(format!("spawn `{text}` is not `x y z`"))),
    }
}

fn given(s: &str) -> Option<String> {
    (!s.is_empty()).then(|| s.to_owned())
}

/// The block writes of two packed lists: 12 bytes a position, 4 bytes a state.
fn writes(positions: &[u8], states: &[u8]) -> Result<Vec<BlockWrite>, ContractError> {
    let count = states.len() / 4;
    if !states.len().is_multiple_of(4) || positions.len() != count * 12 {
        return Err(failed(
            "positions are 12 bytes each and states are 4 bytes, one for each position",
        ));
    }
    if count > MAX_WRITES {
        return Err(failed(format!("at most {MAX_WRITES} blocks in one call")));
    }
    let word = |b: &[u8]| [b[0], b[1], b[2], b[3]];
    Ok(positions
        .chunks_exact(12)
        .zip(states.chunks_exact(4))
        .map(|(p, s)| {
            let at = [0, 4, 8].map(|i| i32::from_le_bytes(word(&p[i..])));
            (at, u32::from_le_bytes(word(s)))
        })
        .collect())
}

fn done(r: Result<(), String>) -> Result<Value, ContractError> {
    r.map(|()| Value::Unit).map_err(failed)
}

/// Answers one call.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    contract: &str,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    match (contract, function, args) {
        (
            "host:worlds/manage",
            "create",
            [
                Value::Str(id),
                Value::Str(spawn),
                Value::Str(template),
                Value::Str(generator),
                Value::Str(seed),
            ],
        ) => {
            let from = CopyRequest {
                template: given(template),
                generator: given(generator),
                seed: loam_world::seed_from_text(seed),
            };
            worlds
                .create(by, id, parse_spawn(spawn)?, from)
                .map(Value::Handle)
                .map_err(failed)
        }
        ("host:worlds/manage", "unload", [Value::Handle(w)]) => done(worlds.unload(by, *w)),
        ("host:worlds/manage", "reset", [Value::Handle(w)]) => done(worlds.reset(by, *w)),
        ("host:worlds/manage", "move-player", [Value::Handle(p), Value::Handle(w)]) => {
            done(worlds.move_player(by, *p, *w))
        }
        ("host:blocks/write", "set", [Value::Handle(w), Value::Bytes(p), Value::Bytes(s)]) => {
            done(worlds.set_blocks(by, *w, writes(p, s)?))
        }
        (
            "host:templates/write",
            "save-template",
            [Value::Handle(w), Value::Str(id), Value::Str(path)],
        ) => done(worlds.save_template(by, *w, id, path)),
        (_, f, _) => Err(bad(f)),
    }
}
