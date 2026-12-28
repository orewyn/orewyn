//! The screen of a structure block.

use crate::edge::states::position::coords;
use orewyn_shared::world::behaviour::{StructureMirror, StructureRotation};

use crate::model::{
    ClientAction, StructureButton, StructureMode, StructureSettings, StructureSubmit,
};
use crate::protocol::generated::play::Serverbound;
use crate::protocol::generated::types::{
    Mirror, Rotation, StructureMode as WireMode, StructureUpdateType,
};

/// The action that a packet reports, if it is from this screen.
pub(crate) fn action(packet: &Serverbound) -> Option<ClientAction> {
    let Serverbound::SetStructureBlock(s) = packet else {
        return None;
    };
    let limit = crate::model::MAX_STRUCTURE_SIDE;
    let offset = [s.offset_x, s.offset_y, s.offset_z].map(|v| i32::from(v).clamp(-limit, limit));
    let size = [s.size_x, s.size_y, s.size_z].map(|v| i32::from(v).clamp(0, limit));
    Some(ClientAction::SetStructureBlock(Box::new(StructureSubmit {
        pos: coords(s.pos),
        button: match s.update_type {
            StructureUpdateType::UpdateData => StructureButton::Done,
            StructureUpdateType::SaveArea => StructureButton::Save,
            StructureUpdateType::LoadArea => StructureButton::Load,
            StructureUpdateType::ScanArea => StructureButton::Detect,
        },
        settings: StructureSettings {
            mode: match s.mode {
                WireMode::Save => StructureMode::Save,
                WireMode::Load => StructureMode::Load,
                WireMode::Corner => StructureMode::Corner,
                WireMode::Data => StructureMode::Data,
            },
            name: s.name.as_str().to_owned(),
            metadata: s.data.as_str().to_owned(),
            offset,
            size,
            mirror: match s.mirror {
                Mirror::None => StructureMirror::None,
                Mirror::LeftRight => StructureMirror::LeftRight,
                Mirror::FrontBack => StructureMirror::FrontBack,
            },
            rotation: rotation(s.rotation),
            integrity: if s.integrity.is_nan() {
                0.0
            } else {
                s.integrity.clamp(0.0, 1.0)
            },
            seed: s.seed.0,
            ignore_entities: s.flags.ignore_entities,
            strict: s.flags.strict,
            show_air: s.flags.show_air,
            show_bounding_box: s.flags.show_bounding_box,
            ..StructureSettings::default()
        },
    })))
}

pub(super) const fn rotation(r: Rotation) -> StructureRotation {
    match r {
        Rotation::None => StructureRotation::None,
        Rotation::Clockwise90 => StructureRotation::Clockwise90,
        Rotation::Clockwise180 => StructureRotation::Half,
        Rotation::Counterclockwise90 => StructureRotation::Counterclockwise90,
    }
}
