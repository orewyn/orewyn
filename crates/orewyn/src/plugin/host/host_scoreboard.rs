//! The host contracts `host:scoreboard/read` and `write`
//! ([ADR-0719](../../../docs/adr/ADR-0719-the-instance-keeps-the-scoreboard.md)).

use crate::kernel::{Sender, Worlds};
use crate::model::scoreboard::{self, ObjectiveBasics, ScoreChange, Scoreboard, Slot};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_items;
use crate::plugin::host::host_worlds::done;

mod looks;
mod teams;

/// Appends a text of a packed list.
fn pack(out: &mut Vec<u8>, text: &[u8]) {
    let length = u32::try_from(text.len()).unwrap_or(u32::MAX);
    out.extend_from_slice(&length.to_le_bytes());
    out.extend_from_slice(text);
}

/// Answers one call of `host:scoreboard/read`.
pub(crate) fn read(
    worlds: &Worlds,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let board = worlds.scoreboard().map_err(failed)?;
    Ok(match (function, args) {
        ("objectives", []) => Value::Bytes(objectives(&board)),
        ("score", [Value::Str(holder), Value::Str(objective)]) => {
            let score = board.score(holder, objective).map(|s| {
                let mut out = s.value.to_le_bytes().to_vec();
                out.push(u8::from(s.enabled));
                out
            });
            Value::Bytes(score.unwrap_or_default())
        }
        ("scores", [Value::Str(objective)]) => {
            let mut out = Vec::new();
            for (holder, score) in board.scores(objective) {
                pack(&mut out, holder.as_bytes());
                out.extend_from_slice(&score.value.to_le_bytes());
            }
            Value::Bytes(out)
        }
        ("display", [Value::Str(slot)]) => {
            let slot = Slot::parse(slot).map_err(failed)?;
            Value::Str(board.shown(slot).unwrap_or_default().to_owned())
        }
        ("objective" | "score-looks", _) => looks::read(&board, function, args)?,
        _ => return teams::read(&board, function, args),
    })
}

fn objectives(board: &Scoreboard) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, objective) in board.objectives() {
        pack(&mut out, name.as_bytes());
        pack(&mut out, objective.title.to_plain().as_bytes());
        out.push(u8::from(objective.hearts) | u8::from(objective.trigger()) << 1);
    }
    out
}

/// Answers one call of `host:scoreboard/write`.
pub(crate) fn write(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let change = change(worlds, function, args)?;
    done(worlds.queue_scoreboard(by, change))
}

/// An objective's name that a call may give.
fn named(name: &str) -> Result<String, ContractError> {
    scoreboard::objective_name(name).map_err(failed)?;
    Ok(name.to_owned())
}

fn holder(holder: &str) -> Result<String, ContractError> {
    scoreboard::holder_name(holder).map_err(failed)?;
    Ok(holder.to_owned())
}

/// The change that a call asks for; what only the scoreboard can tell is checked when it
/// applies.
fn change(worlds: &Worlds, function: &str, args: &[Value]) -> Result<ScoreChange, ContractError> {
    Ok(match (function, args) {
        (
            "set-objective",
            [
                Value::Str(name),
                Value::Bytes(title),
                Value::Bool(hearts),
                Value::Bool(trigger),
            ],
        ) => {
            let items = worlds.item_data().unwrap_or_default();
            let basics = ObjectiveBasics {
                title: host_items::text(&items.table, title)?,
                hearts: *hearts,
                trigger: *trigger,
            };
            ScoreChange::SetObjective(named(name)?, basics)
        }
        ("remove-objective", [Value::Str(name)]) => ScoreChange::RemoveObjective(named(name)?),
        (
            "set-score",
            [
                Value::Str(who),
                Value::Str(objective),
                Value::S32(value),
                Value::Bool(add),
            ],
        ) => ScoreChange::Score {
            holder: holder(who)?,
            objective: named(objective)?,
            value: *value,
            add: *add,
        },
        ("remove-score", [Value::Str(who), Value::Str(objective)]) => {
            let objective = (!objective.is_empty())
                .then(|| named(objective))
                .transpose()?;
            ScoreChange::RemoveScore(holder(who)?, objective)
        }
        ("set-trigger", [Value::Str(who), Value::Str(objective), Value::Bool(enabled)]) => {
            ScoreChange::SetTrigger {
                holder: holder(who)?,
                objective: named(objective)?,
                enabled: *enabled,
            }
        }
        (
            "take-trigger",
            [
                Value::Str(who),
                Value::Str(objective),
                Value::S32(value),
                Value::Bool(add),
            ],
        ) => ScoreChange::TakeTrigger {
            holder: holder(who)?,
            objective: named(objective)?,
            value: *value,
            add: *add,
        },
        ("set-display", [Value::Str(slot), Value::Str(objective)]) => {
            let objective = (!objective.is_empty())
                .then(|| named(objective))
                .transpose()?;
            ScoreChange::Display(Slot::parse(slot).map_err(failed)?, objective)
        }
        (
            "set-criterion"
            | "set-objective-format"
            | "set-auto-update"
            | "set-score-name"
            | "set-score-format",
            _,
        ) => looks::change(worlds, function, args)?,
        _ => ScoreChange::Team(teams::change(worlds, function, args)?),
    })
}
