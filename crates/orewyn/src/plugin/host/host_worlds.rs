//! The host contracts that change worlds: `host:worlds/manage`, `host:templates/write` and
//! `host:saved-worlds`.

use crate::kernel::{CopyRequest, NewWorld, Sender, Worlds};
use crate::plugin::contracts::{ContractError, Value};

use crate::plugin::host::host_api::{bad, failed};

pub(crate) fn parse_spawn(text: &str) -> Result<Option<(f64, f64, f64)>, ContractError> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    let n: Vec<f64> = text
        .split_whitespace()
        .filter_map(|p| p.parse::<f64>().ok().filter(|v| v.is_finite()))
        .collect();
    match n.as_slice() {
        [x, y, z] if text.split_whitespace().count() == 3 => Ok(Some((*x, *y, *z))),
        _ => Err(failed(format!("`{text}` is not a position `x y z`"))),
    }
}

fn given(s: &str) -> Option<String> {
    (!s.is_empty()).then(|| s.to_owned())
}

pub(super) fn done(r: Result<(), String>) -> Result<Value, ContractError> {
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
        ("host:worlds/manage", f, [Value::Handle(w), rest @ ..]) if f.starts_with("set-") => {
            crate::plugin::host::host_world_settings::set(worlds, by, f, *w, rest)
        }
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
                seed: orewyn_shared::world::seed_from_text(seed),
            };
            worlds
                .create(by, id, parse_spawn(spawn)?, from)
                .map(Value::Handle)
                .map_err(failed)
        }
        ("host:worlds/manage", "unload", [Value::Handle(w)]) => done(worlds.unload(by, *w)),
        ("host:worlds/manage", "reset", [Value::Handle(w)]) => done(worlds.reset(by, *w)),
        ("host:worlds/manage", "move-player", [Value::Handle(p), Value::Handle(w)]) => {
            done(worlds.move_player(by, *p, *w, None))
        }
        (
            "host:worlds/manage",
            "move-player-to",
            [Value::Handle(p), Value::Handle(w), Value::Str(position)],
        ) => {
            let at = parse_spawn(position)?.ok_or_else(|| failed("a position is `x y z`"))?;
            done(worlds.move_player(by, *p, *w, Some(at)))
        }
        (
            "host:worlds/manage",
            f @ ("keep-chunk" | "release-chunk"),
            [Value::Handle(w), Value::S32(x), Value::S32(z)],
        ) => done(worlds.chunk_ticket(by, *w, [*x, *z], f == "keep-chunk")),
        (
            "host:templates/write",
            "save-template",
            [Value::Handle(w), Value::Str(id), Value::Str(path)],
        ) => done(worlds.save_template(by, *w, id, path)),
        (c, f, a) if c.starts_with("host:saved-worlds/") => saved(worlds, by, c, f, a),
        (_, f, _) => Err(bad(f)),
    }
}

/// Answers one call of `host:saved-worlds`.
fn saved(
    worlds: &Worlds,
    by: &Sender<'_>,
    contract: &str,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    match (contract, function, args) {
        (
            "host:saved-worlds/manage",
            "create",
            [
                Value::Str(id),
                Value::Str(spawn),
                Value::Str(generator),
                Value::Str(seed),
            ],
        ) => {
            let new = NewWorld {
                id: id.clone(),
                spawn: parse_spawn(spawn)?,
                generator: given(generator),
                seed: orewyn_shared::world::seed_from_text(seed),
            };
            worlds
                .create_saved(by, new)
                .map(Value::Handle)
                .map_err(failed)
        }
        ("host:saved-worlds/manage", "load", [Value::Str(id)]) => {
            worlds.load_saved(by, id).map(Value::Handle).map_err(failed)
        }
        ("host:saved-worlds/manage", "copy", [Value::Str(source), Value::Str(target)]) => {
            done(worlds.copy_saved(by, source, target))
        }
        ("host:saved-worlds/manage", "all", []) => worlds
            .saved_worlds()
            .map(|ids| Value::Str(ids.join("\n")))
            .map_err(failed),
        ("host:saved-worlds/delete", "delete-world", [Value::Str(id)]) => {
            done(worlds.delete_saved(by, id))
        }
        (_, f, _) => Err(bad(f)),
    }
}
