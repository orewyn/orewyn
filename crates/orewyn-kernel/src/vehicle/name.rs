//! What clients are told of a vehicle from its saved entity: its custom name, and the command
//! and last output of a command block minecart.

use std::sync::OnceLock;

use crate::model::{AppearanceFormat, Metadata, MetadataValue, Text};

/// The metadata indices of a custom name and of whether it always shows.
const NAMES: std::ops::RangeInclusive<u8> = 2..=3;

/// The indices of the command and the last output of a command block minecart.
const SCREEN: &[u8] = &[13, 14];

/// Read from the saved entity once: what changes a vehicle's data starts a new one.
#[derive(Debug, Clone, Default)]
pub(crate) struct ShownName(OnceLock<Vec<Metadata>>);

impl ShownName {
    /// The values of the synchronised data that come from the saved entity `nbt` of the type `kind`.
    pub(crate) fn metadata(
        &self,
        format: Option<&dyn AppearanceFormat>,
        kind: &str,
        nbt: &[u8],
    ) -> &[Metadata] {
        self.0.get_or_init(|| {
            let kind = kind.trim_start_matches("minecraft:");
            let mut shown = format.map_or_else(Vec::new, |f| f.appearance(kind, nbt));
            let screen = if kind == "command_block_minecart" {
                SCREEN
            } else {
                &[]
            };
            shown.retain(|(index, _)| NAMES.contains(index) || screen.contains(index));
            shown
        })
    }

    /// The custom name that it shows, if it has one.
    pub(crate) fn text(
        &self,
        format: Option<&dyn AppearanceFormat>,
        kind: &str,
        nbt: &[u8],
    ) -> Option<Text> {
        let name = self.metadata(format, kind, nbt).iter();
        name.into_iter().find_map(|(_, value)| match value {
            MetadataValue::OptionalText(text) => Some(text.clone()),
            _ => None,
        })
    }
}
