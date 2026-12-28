//! The screen of a jigsaw block.

use crate::edge::states::position::coords;
use crate::model::{ClientAction, JigsawScreen, JigsawSettings};
use crate::protocol::generated::play::Serverbound;

/// The most pieces deep that the screen's slider asks for.
const MAX_LEVELS: i32 = 20;

/// The action that a packet reports, if it is from this screen.
pub(crate) fn action(packet: &Serverbound) -> Option<ClientAction> {
    let screen = match packet {
        Serverbound::SetJigsawBlock(s) => JigsawScreen::Set {
            pos: coords(s.pos),
            settings: JigsawSettings {
                name: s.name.as_str().to_owned(),
                target: s.target.as_str().to_owned(),
                pool: s.pool.as_str().to_owned(),
                final_state: s.final_state.as_str().to_owned(),
                joint: match s.joint.as_str() {
                    "aligned" => "aligned".to_owned(),
                    _ => "rollable".to_owned(),
                },
                placement_priority: s.placement_priority.0,
                selection_priority: s.selection_priority.0,
            },
        },
        Serverbound::JigsawGenerate(g) => JigsawScreen::Generate {
            pos: coords(g.pos),
            levels: g.levels.0.clamp(0, MAX_LEVELS),
            keep_jigsaws: g.keep_jigsaws,
        },
        _ => return None,
    };
    Some(ClientAction::Jigsaw(Box::new(screen)))
}
