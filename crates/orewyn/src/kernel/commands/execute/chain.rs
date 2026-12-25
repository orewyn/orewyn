//! The text of a chain: its steps and its command, and the letters of `align`.

use crate::model::command::{Step, parse_chain};

/// The steps of a line and the command at its end. `run execute` only goes on with more
/// steps, so it is read as such, however often it is written.
pub(super) fn flatten(line: &str) -> Result<(Vec<Step>, Option<&str>), String> {
    let mut chain = parse_chain(line)?;
    let mut steps = std::mem::take(&mut chain.steps);
    while let Some(rest) = chain
        .run
        .and_then(|c| c.strip_prefix('/').unwrap_or(c).strip_prefix("execute "))
    {
        chain = parse_chain(rest)?;
        steps.append(&mut chain.steps);
    }
    Ok((steps, chain.run))
}

/// The command that a chain ends in.
pub(in crate::kernel::commands) fn command_of(chain: &str) -> Result<Option<&str>, String> {
    Ok(flatten(chain)?.1)
}

/// Which of x, y and z `align` rounds down.
pub(super) fn axes(text: &str) -> Result<[bool; 3], String> {
    let mut out = [false; 3];
    for c in text.chars() {
        let at = "xyz".find(c);
        match at.and_then(|i| out.get_mut(i)) {
            Some(axis) if !*axis => *axis = true,
            _ => return Err("Invalid swizzle, expected combination of 'x', 'y' and 'z'".to_owned()),
        }
    }
    Ok(out)
}
