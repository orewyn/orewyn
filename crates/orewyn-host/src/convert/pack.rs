//! The client's word on a resource pack, to the event's type.

use crate::model::{PackAnswer, PackState};
use crate::plugin::host::bindings::orewyn::player::events as pe;

pub(super) fn resource_pack(a: &PackAnswer) -> pe::ClientAction {
    pe::ClientAction::ResourcePack(pe::ResourcePack {
        plugin: a.plugin.clone(),
        pack: a.number,
        state: match a.state {
            PackState::Loaded => pe::PackState::Loaded,
            PackState::Declined => pe::PackState::Declined,
            PackState::FailedDownload => pe::PackState::FailedDownload,
            PackState::Accepted => pe::PackState::Accepted,
            PackState::Downloaded => pe::PackState::Downloaded,
            PackState::InvalidUrl => pe::PackState::InvalidUrl,
            PackState::FailedReload => pe::PackState::FailedReload,
            PackState::Discarded => pe::PackState::Discarded,
        },
    })
}
