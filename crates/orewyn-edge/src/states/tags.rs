//! The tags that a reload of the data packs changed.

use std::sync::Arc;

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::registries::registry_tags;
use crate::model::Tags;
use crate::protocol::generated::play::clientbound::UpdateTags;
use crate::protocol::marker;

/// Tells a player the tags, and keeps them for the clients that join this edge later, which
/// on a proxy does not share them with the kernel.
pub(super) async fn send(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    tags: Tags,
) -> Result<(), EdgeError> {
    let registries = registry_tags(&tags)?;
    ctx.settings.tags.set(Arc::new(tags));
    io.send(&UpdateTags { registries }).await
}
