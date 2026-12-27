//! What a packet shows about the tab list.

use super::Other;
use crate::protocol::generated::play::Clientbound;
use crate::tools::testclient::markup::markup;

pub(super) fn other(packet: &Clientbound) -> Option<Other> {
    Some(match packet {
        Clientbound::PlayerInfoUpdate(u) => {
            let e = u.entries.items().first()?;
            Other::Listed {
                uuid: e.profile_id,
                name: e.add_player.as_ref().map(|a| a.name.as_str().to_owned()),
                mode: e.game_mode.map(|m| m as u8),
                listed: e.listed,
                display: e.display_name.as_ref().map(|n| n.as_ref().map(markup)),
                order: e.list_order.map(|o| o.0),
                skin: e.add_player.as_ref().and_then(|a| {
                    let textures = a
                        .properties
                        .iter()
                        .find(|p| p.name.as_str() == "textures")?;
                    let signature = textures.signature.as_ref();
                    Some((
                        textures.value.as_str().to_owned(),
                        signature.map(|s| s.as_str().to_owned()),
                    ))
                }),
            }
        }
        Clientbound::TabList(t) => Other::Header {
            header: markup(&t.header),
            footer: markup(&t.footer),
        },
        Clientbound::PlayerInfoRemove(r) => Other::Unlisted(r.profile_ids.to_vec()),
        _ => return None,
    })
}
