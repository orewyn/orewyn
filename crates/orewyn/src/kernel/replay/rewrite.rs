//! Copying a recording with its records edited, for crash reports.

use std::io::Write;

use crate::kernel::replay::file::{MAGIC, Records, write_record};
use crate::kernel::replay::{Header, ReplayError, TickRecord, write_header};

/// Writes the recording in `bytes` to `out`, passing each tick through `edit`.
/// A record that was cut off at the end (the process died while writing it) is
/// left out. Returns the number of ticks written.
///
/// # Errors
///
/// `bytes` is not a recording, a complete record does not parse, or a write fails.
pub fn rewrite(
    bytes: &[u8],
    out: &mut impl Write,
    mut edit: impl FnMut(&mut TickRecord),
) -> Result<usize, ReplayError> {
    let body = bytes.strip_prefix(MAGIC).ok_or(ReplayError::Magic)?;
    let mut records = Records { rest: body };
    let header: Header = records
        .next_record(0, 0)?
        .ok_or(ReplayError::Truncated { ticks: 0 })?;
    write_header(out, &header)?;
    let mut ticks = 0;
    loop {
        match records.next_record::<TickRecord>(ticks + 1, ticks) {
            Ok(Some(mut tick)) => {
                edit(&mut tick);
                write_record(out, &tick)?;
                ticks += 1;
            }
            Ok(None) | Err(ReplayError::Truncated { .. }) => return Ok(ticks),
            Err(e) => return Err(e),
        }
    }
}
