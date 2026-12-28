//! The host contracts that change worlds: `host:worlds/manage`, `host:templates/write` and
//! `host:saved-worlds`.

use crate::kernel::{Sender, Worlds};
use crate::model::GameMode;
use crate::plugin::contracts::{ContractError, Value};

use crate::plugin::host::host_api::{bad, failed};

/// A position of a world: every number finite.
pub(super) fn point(x: f64, y: f64, z: f64) -> Result<(f64, f64, f64), ContractError> {
    if [x, y, z].iter().all(|v| v.is_finite()) {
        Ok((x, y, z))
    } else {
        Err(failed(format!("`{x} {y} {z}` is not a position `x y z`")))
    }
}

pub(super) fn given(s: &str) -> Option<String> {
    (!s.is_empty()).then(|| s.to_owned())
}

pub(super) fn done(r: Result<(), String>) -> Result<Value, ContractError> {
    done_unit(r).map(|()| Value::Unit)
}

pub(super) fn done_unit(r: Result<(), String>) -> Result<(), ContractError> {
    r.map_err(failed)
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
        ("host:worlds/manage", "set-default-game-mode", [Value::Str(mode)]) => {
            let mode = GameMode::parse(mode)
                .ok_or_else(|| failed(format!("unknown game mode `{mode}`")))?;
            done(worlds.set_default_game_mode(by, mode))
        }
        ("host:worlds/manage", "unload", [Value::Handle(w)]) => done(worlds.unload(by, *w)),
        ("host:worlds/manage", "reset", [Value::Handle(w)]) => done(worlds.reset(by, *w)),
        ("host:worlds/manage", "move-player", [Value::Handle(p), Value::Handle(w)]) => {
            done(worlds.move_player(by, *p, *w, None))
        }
        (
            "host:worlds/manage",
            f @ ("keep-chunk" | "release-chunk"),
            [Value::Handle(w), Value::S32(x), Value::S32(z)],
        ) => done(worlds.chunk_ticket(by, *w, [*x, *z], f == "keep-chunk")),
        (
            "host:worlds/manage",
            f @ ("add-forced-chunk" | "remove-forced-chunk"),
            [Value::Handle(w), Value::S32(x), Value::S32(z)],
        ) => done(worlds.forced_chunk(by, *w, [*x, *z], f == "add-forced-chunk")),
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
