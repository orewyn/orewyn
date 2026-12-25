//! The part of a plugin click.

use super::super::extra::PluginClick;
use super::{take, utf8};

/// The longest data of a plugin click, in bytes.
pub(super) const MAX_CLICK_DATA: usize = 256;
/// The longest life of a plugin click: a day.
const MAX_CLICK_MILLIS: u32 = 86_400_000;

/// The number (4 bytes), the uses (2), the milliseconds (4), then the data.
pub(super) fn plugin_click(mut value: &[u8]) -> Result<PluginClick, String> {
    let mut id = [0; 4];
    let mut uses = [0; 2];
    let mut millis = [0; 4];
    id.copy_from_slice(take(&mut value, 4)?);
    uses.copy_from_slice(take(&mut value, 2)?);
    millis.copy_from_slice(take(&mut value, 4)?);
    let (uses, millis) = (u16::from_le_bytes(uses), u32::from_le_bytes(millis));
    if uses == 0 || !(1..=MAX_CLICK_MILLIS).contains(&millis) {
        return Err("a click has at least one use and lasts at most a day".to_owned());
    }
    if value.len() > MAX_CLICK_DATA {
        return Err(format!(
            "the data of a click is at most {MAX_CLICK_DATA} bytes"
        ));
    }
    Ok(PluginClick {
        plugin: String::new(),
        id: u32::from_le_bytes(id),
        data: utf8(value)?,
        uses,
        millis,
        token: 0,
    })
}
