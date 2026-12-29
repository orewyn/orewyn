//! The criterion, number formats and display names of `host:scoreboard`
//! ([ADR-2574](../../../../docs/adr/ADR-2574-the-scoreboard-keeps-what-it-does-not-act-on.md)).

use crate::kernel::Worlds;
use crate::model::Text;
use crate::model::scoreboard::{
    self, NumberFormat, ObjectiveOption, ScoreChange, ScoreLook, Scoreboard,
};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_items;

use super::{holder, named, pack};

/// The most bytes of a display name or a number format: a scoreboard holds many of them.
const MAX_LOOK: usize = 1024;

/// The first byte of each number format.
const BLANK: u8 = 0;
const STYLED: u8 = 1;
const FIXED: u8 = 2;

fn packed_format(format: Option<&NumberFormat>) -> Vec<u8> {
    let (kind, text) = match format {
        None => return Vec::new(),
        Some(NumberFormat::Blank) => (BLANK, None),
        Some(NumberFormat::Styled(text)) => (STYLED, Some(text)),
        Some(NumberFormat::Fixed(text)) => (FIXED, Some(text)),
    };
    let mut out = vec![kind];
    out.extend(text.map(Text::to_wire).unwrap_or_default());
    out
}

/// Answers `objective` and `score-looks` of `host:scoreboard/read`.
pub(super) fn read(
    board: &Scoreboard,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let mut out = Vec::new();
    match (function, args) {
        ("objective", [Value::Str(name)]) => {
            if let Some(objective) = board.objective(name) {
                pack(&mut out, &objective.title.to_wire());
                pack(&mut out, objective.criterion.as_bytes());
                let format = packed_format(objective.number_format.as_ref());
                pack(&mut out, &format);
                let flags = u8::from(objective.hearts) | u8::from(objective.auto_update) << 1;
                out.push(flags);
            }
        }
        ("score-looks", [Value::Str(who), Value::Str(objective)]) => {
            if let Some(looks) = board.looks(who, objective) {
                let name = looks.name.as_ref().map(Text::to_wire);
                pack(&mut out, &name.unwrap_or_default());
                pack(&mut out, &packed_format(looks.number_format.as_ref()));
            }
        }
        (f, _) => return Err(bad(f)),
    }
    Ok(Value::Bytes(out))
}

/// The text of a call, none where it is empty.
fn text(worlds: &Worlds, bytes: &[u8]) -> Result<Option<Text>, ContractError> {
    if bytes.len() > MAX_LOOK {
        return Err(failed(format!(
            "a name or a number format is at most {MAX_LOOK} bytes"
        )));
    }
    if bytes.is_empty() {
        return Ok(None);
    }
    let items = worlds.item_data().unwrap_or_default();
    host_items::text(&items.table, bytes).map(Some)
}

fn format(worlds: &Worlds, bytes: &[u8]) -> Result<Option<NumberFormat>, ContractError> {
    let Some((&kind, rest)) = bytes.split_first() else {
        return Ok(None);
    };
    let unknown = || failed("not a number format".to_owned());
    Ok(Some(match (kind, text(worlds, rest)?) {
        (BLANK, None) => NumberFormat::Blank,
        (STYLED, Some(text)) => NumberFormat::styled(text),
        (FIXED, Some(text)) => NumberFormat::Fixed(text),
        _ => return Err(unknown()),
    }))
}

/// The change that a call of `host:scoreboard/write` about looks asks for.
pub(super) fn change(
    worlds: &Worlds,
    function: &str,
    args: &[Value],
) -> Result<ScoreChange, ContractError> {
    let option = |name: &str, option| Ok(ScoreChange::ObjectiveOption(named(name)?, option));
    let look = |who: &str, objective: &str, look| {
        Ok(ScoreChange::ScoreLook {
            holder: holder(who)?,
            objective: named(objective)?,
            look,
        })
    };
    match (function, args) {
        ("set-criterion", [Value::Str(name), Value::Str(criterion)]) => {
            scoreboard::criterion_name(criterion).map_err(failed)?;
            option(name, ObjectiveOption::Criterion(criterion.clone()))
        }
        ("set-objective-format", [Value::Str(name), Value::Bytes(bytes)]) => {
            option(name, ObjectiveOption::NumberFormat(format(worlds, bytes)?))
        }
        ("set-auto-update", [Value::Str(name), Value::Bool(on)]) => {
            option(name, ObjectiveOption::AutoUpdate(*on))
        }
        ("set-score-name", [Value::Str(who), Value::Str(objective), Value::Bytes(bytes)]) => {
            look(who, objective, ScoreLook::Name(text(worlds, bytes)?))
        }
        ("set-score-format", [Value::Str(who), Value::Str(objective), Value::Bytes(bytes)]) => {
            look(
                who,
                objective,
                ScoreLook::NumberFormat(format(worlds, bytes)?),
            )
        }
        (f, _) => Err(bad(f)),
    }
}
