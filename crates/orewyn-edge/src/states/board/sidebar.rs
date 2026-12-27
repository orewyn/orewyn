//! The sidebar.

use crate::model::Text;
use crate::protocol::generated::play::clientbound::{ResetScore, SetScore};
use crate::protocol::generated::types::{NumberFormat, ObjectiveDisplay, ObjectiveRenderType};
use crate::protocol::{BoundedString, VarInt, marker};

use super::{Board, name, objective, remove_objective};
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::world::component;

/// The objective that holds the sidebar's lines.
const OBJECTIVE: &str = "orewyn_sidebar";
/// The display slot of the sidebar.
const SLOT: i32 = 1;

/// The score holder of line `i`; the line's text hides it.
fn owner(i: usize) -> BoundedString<32_767> {
    name(&format!("orewyn_line_{i:02}"))
}

impl Board {
    /// Shows the sidebar or changes it; lines that are gone are reset.
    pub(super) async fn sidebar(
        &mut self,
        io: &mut Io<marker::Play>,
        title: &Text,
        lines: &[(Text, Option<Text>)],
    ) -> Result<(), EdgeError> {
        let display = ObjectiveDisplay {
            display_name: component(title)?,
            render_type: ObjectiveRenderType::Integer,
            number_format: Some(NumberFormat::Blank),
        };
        let old = self.sidebar.replace(lines.len());
        objective(io, OBJECTIVE, SLOT, display, old.is_some()).await?;
        if old.is_none() {
            self.hide_team_sidebars(io).await?;
        }
        // The sidebar sorts by score, highest first.
        for ((i, (line, text)), score) in lines.iter().enumerate().zip((1..=lines.len()).rev()) {
            let number_format = match text {
                Some(text) => Some(NumberFormat::Fixed {
                    value: component(text)?,
                }),
                None => None,
            };
            io.send(&SetScore {
                owner: owner(i),
                objective: name(OBJECTIVE),
                score: VarInt(i32::try_from(score).unwrap_or(i32::MAX)),
                display: Some(component(line)?),
                number_format,
            })
            .await?;
        }
        for i in lines.len()..old.unwrap_or(0) {
            io.send(&ResetScore {
                owner: owner(i),
                objective_name: Some(name(OBJECTIVE)),
            })
            .await?;
        }
        Ok(())
    }

    /// Takes the sidebar away, if the client shows it.
    pub(super) async fn clear_sidebar(
        &mut self,
        io: &mut Io<marker::Play>,
    ) -> Result<(), EdgeError> {
        if self.sidebar.take().is_none() {
            return Ok(());
        }
        remove_objective(io, OBJECTIVE).await?;
        self.give_back_sidebars(io).await
    }
}
