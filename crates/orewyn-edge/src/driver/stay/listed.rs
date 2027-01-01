//! The place of a player in the roster of an instance.

use crate::model::ConnectionInfo;
use crate::net::auth::session::Profile;

use crate::edge::context::EdgeContext;
use crate::edge::roster::Member;

/// Puts the player in the roster, before the kernel can name them to others,
/// and returns their entity ID.
/// A player who stays in play keeps the ID: only a login packet changes it.
pub(super) fn list(
    ctx: &EdgeContext,
    profile: &Profile,
    connection: &ConnectionInfo,
    keep: Option<i32>,
) -> i32 {
    let entity_id = keep.unwrap_or_else(|| ctx.shared.entity_id());
    ctx.roster.add(Member {
        entity_id,
        profile: profile.clone(),
        skin_parts: connection.client.skin_parts,
        allows_listing: connection.client.allows_listing,
        vanished: false,
        nickname: None,
    });
    entity_id
}
