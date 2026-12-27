//! The glowing outlines that this client is shown: a flag of the entity, which is put on
//! top of its own flags, and a team for the colour
//! ([ADR-0383](../../../../../docs/adr/ADR-0383-plugins-outline-entities-for-viewers.md)).

use std::collections::BTreeMap;

use crate::model::{Metadata, MetadataValue, Outline};
use crate::protocol::marker;

use super::Others;
use crate::edge::states::board::Board;
use crate::edge::states::entity::data;
use crate::edge::{context::EdgeContext, error::EdgeError, io::Io};

/// The bit of an outline in the shared flags, the value at index 0.
const GLOWING: i8 = 0x40;

/// The outlines, and the shared flags of the entities as their own state has them.
#[derive(Debug, Default)]
pub(super) struct Glows {
    /// Only the flags that are not all off, by kernel ID.
    flags: BTreeMap<u64, i8>,
    outlines: BTreeMap<u64, Outline>,
}

impl Glows {
    pub(super) fn forget(&mut self, id: u64) {
        self.flags.remove(&id);
    }

    /// The client forgot every entity; the outlines stay for when they come again.
    pub(super) fn respawned(&mut self) {
        self.flags.clear();
    }

    /// Notes the flags in `values`, if they are among them.
    fn note(&mut self, id: u64, values: &[Metadata]) -> bool {
        let flags = values.iter().find_map(|(i, v)| match v {
            MetadataValue::Byte(flags) if *i == 0 => Some(*flags),
            _ => None,
        });
        match flags {
            Some(0) => self.forget(id),
            Some(flags) => {
                self.flags.insert(id, flags);
            }
            None => {}
        }
        flags.is_some()
    }

    fn shown_flags(&self, id: u64) -> Metadata {
        let own = self.flags.get(&id).copied().unwrap_or(0);
        let outline = self.outlines.get(&id).map_or(0, |_| GLOWING);
        (0, MetadataValue::Byte(own | outline))
    }
}

impl Others {
    /// The client was just sent values of an entity: an outline goes on top again.
    pub(super) async fn keep_outline(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        id: u64,
        values: &[Metadata],
    ) -> Result<(), EdgeError> {
        let flags = self.glows.note(id, values);
        if flags && self.glows.outlines.contains_key(&id) {
            self.send_flags(io, ctx, id).await?;
        }
        Ok(())
    }

    /// An entity that was just spawned gets its outline.
    pub(super) async fn outline_spawned(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        id: u64,
        values: &[Metadata],
    ) -> Result<(), EdgeError> {
        self.glows.note(id, values);
        if self.glows.outlines.contains_key(&id) {
            self.send_flags(io, ctx, id).await?;
        }
        Ok(())
    }

    /// Outlines an entity, shown now or later, or ends its outline.
    pub(crate) async fn outline(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        board: &mut Board,
        id: u64,
        outline: Option<Outline>,
    ) -> Result<(), EdgeError> {
        let old = match outline.clone() {
            Some(outline) => self.glows.outlines.insert(id, outline),
            None => self.glows.outlines.remove(&id),
        };
        self.send_flags(io, ctx, id).await?;
        // A name that another entity still wears keeps a colour.
        for name in old.iter().chain(&outline).map(|o| &o.name) {
            let mut outlines = self.glows.outlines.values();
            let color = outlines.rfind(|o| o.name == *name).map(|o| o.color);
            board.glow(io, name, color).await?;
        }
        Ok(())
    }

    /// Ends every outline, as when the client leaves the instance.
    pub(crate) async fn end_outlines(
        &mut self,
        io: &mut Io<marker::Play>,
        board: &mut Board,
    ) -> Result<(), EdgeError> {
        for outline in std::mem::take(&mut self.glows.outlines).into_values() {
            board.glow(io, &outline.name, None).await?;
        }
        Ok(())
    }

    async fn send_flags(
        &self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        id: u64,
    ) -> Result<(), EdgeError> {
        let Some(&(client, _)) = self.shown.get(&id) else {
            return Ok(());
        };
        io.send(&data(ctx, client, &[self.glows.shown_flags(id)])?)
            .await
    }
}
