//! What is new of a filled map, as its packet.

use crate::model::map::{MapUpdate, Marker};
use crate::protocol::generated::play::clientbound::MapItemData;
use crate::protocol::generated::types::{MapColorPatch, MapDecoration};
use crate::protocol::{PrefixedBytes, PrefixedVec, TextComponent, VarInt, decode_exact, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;

fn decoration(m: Marker) -> MapDecoration {
    MapDecoration {
        decoration_type: VarInt(m.kind),
        x: m.x,
        y: m.z,
        rot: m.rotation,
        name: m.name.and_then(|n| decode_exact::<TextComponent>(&n).ok()),
    }
}

pub(super) async fn send(io: &mut Io<marker::Play>, update: MapUpdate) -> Result<(), EdgeError> {
    let oversize = |_| EdgeError::Setup("map data".into());
    let markers = update.markers.map(|all| {
        let all = all.into_iter().map(decoration).collect();
        PrefixedVec::new(all).map_err(oversize)
    });
    let colors = match update.patch {
        None => MapColorPatch::None,
        Some(p) => MapColorPatch::Patch {
            width: p.width,
            height: p.height,
            start_x: p.x,
            start_y: p.z,
            colors: PrefixedBytes::new(p.colors).map_err(oversize)?,
        },
    };
    io.send(&MapItemData {
        map_id: VarInt(update.id),
        scale: update.scale.cast_signed(),
        locked: update.locked,
        decorations: markers.transpose()?,
        colors,
    })
    .await
}
