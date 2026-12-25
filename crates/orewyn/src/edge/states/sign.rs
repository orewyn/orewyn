//! The sign editor: opening it, and what it sends back.

use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::world::setup;
use crate::model::{ClientAction, SignSubmit};
use crate::protocol::generated::play::Serverbound;
use crate::protocol::generated::play::clientbound::OpenSignEditor;
use crate::protocol::{Position, VarInt, marker};

/// Vanilla's `SignTextSlot`: 0 is the back, 1 the front.
const FRONT: i32 = 1;

/// The line without its legacy formatting codes, as vanilla strips them.
fn stripped(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        let code = |n: &char| "0123456789abcdefklmnor".contains(n.to_ascii_lowercase());
        if c != '§' || chars.next_if(code).is_none() {
            out.push(c);
        }
    }
    out
}

/// The action that a packet reports, if it is from the sign editor.
pub(crate) fn action(packet: &Serverbound) -> Option<ClientAction> {
    let Serverbound::SignUpdate(s) = packet else {
        return None;
    };
    Some(ClientAction::SignText(Box::new(SignSubmit {
        pos: [s.pos.x(), s.pos.y(), s.pos.z()],
        front: s.slot.0 == FRONT,
        lines: s.lines.each_ref().map(|l| stripped(l.as_str())),
    })))
}

/// Opens the editor on one face of the sign at `pos`.
pub(crate) async fn open(
    io: &mut Io<marker::Play>,
    [x, y, z]: [i32; 3],
    front: bool,
) -> Result<(), EdgeError> {
    let pos = Position::new(x, y, z).map_err(|e| setup(&e))?;
    let slot = VarInt(if front { FRONT } else { 0 });
    io.send(&OpenSignEditor { pos, slot }).await
}

#[cfg(test)]
mod tests {
    use super::stripped;

    #[test]
    fn formatting_codes_go_and_a_lone_sign_stays() {
        assert_eq!(stripped("§cred §Lbold"), "red bold");
        assert_eq!(stripped("5§ §§a"), "5§ §");
    }
}
