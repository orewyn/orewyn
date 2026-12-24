//! The sidebar of `host:display`, and in [`teams`] its teams
//! ([ADR 0118](../../../../docs/adr/0118-host-display.md)).

use std::collections::BTreeMap;

use crate::model::Text;
use crate::protocol::generated::play::clientbound::{
    ResetScore, SetDisplayObjective, SetObjective, SetScore,
};
use crate::protocol::generated::types::{
    NumberFormat, ObjectiveChange, ObjectiveDisplay, ObjectiveRenderType,
};
use crate::protocol::{BoundedString, VarInt, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::world::component;

mod teams;

/// The objective that holds the sidebar's lines.
const OBJECTIVE: &str = "orewyn_sidebar";
/// The display slot of the sidebar.
const SIDEBAR: i32 = 1;

/// The sidebar and the teams the client shows.
#[derive(Debug, Default)]
pub(crate) struct Board {
    /// The sidebar's line count, if the client shows it.
    sidebar: Option<usize>,
    /// The teams of plugins that the client knows.
    teams: BTreeMap<String, teams::Team>,
    /// The team that each member is in on the client, but for the outline.
    home: BTreeMap<String, String>,
    /// The colour, a place in the team colours, of each outlined name.
    glows: BTreeMap<String, u8>,
}

fn name<const N: usize>(s: &str) -> BoundedString<N> {
    BoundedString::truncated(s)
}

/// The score holder of line `i`; the line's text hides it.
fn owner(i: usize) -> BoundedString<32_767> {
    name(&format!("orewyn_line_{i:02}"))
}

impl Board {
    /// Shows the sidebar or changes it; lines that are gone are reset.
    pub(crate) async fn sidebar(
        &mut self,
        io: &mut Io<marker::Play>,
        title: &Text,
        lines: &[Text],
    ) -> Result<(), EdgeError> {
        let display = ObjectiveDisplay {
            display_name: component(title)?,
            render_type: ObjectiveRenderType::Integer,
            number_format: Some(NumberFormat::Blank),
        };
        let old = self.sidebar.replace(lines.len());
        let change = if old.is_some() {
            ObjectiveChange::Change { display }
        } else {
            ObjectiveChange::Add { display }
        };
        io.send(&SetObjective {
            name: name(OBJECTIVE),
            change,
        })
        .await?;
        if old.is_none() {
            io.send(&SetDisplayObjective {
                slot: VarInt(SIDEBAR),
                objective_name: name(OBJECTIVE),
            })
            .await?;
        }
        // The sidebar sorts by score, highest first.
        for ((i, line), score) in lines.iter().enumerate().zip((1..=lines.len()).rev()) {
            io.send(&SetScore {
                owner: owner(i),
                objective: name(OBJECTIVE),
                score: VarInt(i32::try_from(score).unwrap_or(i32::MAX)),
                display: Some(component(line)?),
                number_format: None,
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
    pub(crate) async fn clear_sidebar(
        &mut self,
        io: &mut Io<marker::Play>,
    ) -> Result<(), EdgeError> {
        if self.sidebar.take().is_none() {
            return Ok(());
        }
        io.send(&SetObjective {
            name: name(OBJECTIVE),
            change: ObjectiveChange::Remove,
        })
        .await
    }
}
