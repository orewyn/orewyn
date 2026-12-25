//! Which face of a sign a player looks at, and what a held item does to it.

use orewyn_shared::world::behaviour::Pos;

use crate::model::SignEdit;

/// The thickness of a wall sign's board, half of it off the middle of the block.
pub(super) const WALL_OFFSET: f64 = 0.4375;

/// What a held item does to a face of a sign, and the sound of it.
pub(super) fn applies(item: &str, front: bool) -> Option<(SignEdit, &'static str)> {
    let name = item.strip_prefix("minecraft:")?;
    Some(match name {
        "glow_ink_sac" => (SignEdit::Glow { front, on: true }, "item.glow_ink_sac.use"),
        "ink_sac" => (SignEdit::Glow { front, on: false }, "item.ink_sac.use"),
        "honeycomb" => (SignEdit::Wax, "item.honeycomb.wax_on"),
        _ => {
            let color = name.strip_suffix("_dye")?.to_owned();
            (SignEdit::Dye { front, color }, "item.dye.use")
        }
    })
}

/// Whether someone at `(x, z)` stands before the front face of the sign block at `pos`, which
/// is turned by `yaw` degrees and hangs at `wall` blocks behind its middle.
pub(super) fn faces_front([bx, _, bz]: Pos, yaw: f64, wall: f64, (x, z): (f64, f64)) -> bool {
    let (ahead_x, ahead_z) = (-yaw.to_radians().sin(), yaw.to_radians().cos());
    let dx = x - (f64::from(bx) + 0.5 - ahead_x * wall);
    let dz = z - (f64::from(bz) + 0.5 - ahead_z * wall);
    dx * ahead_x + dz * ahead_z >= 0.0
}

#[cfg(test)]
mod tests {
    use super::faces_front;

    #[test]
    fn the_side_a_player_stands_on_is_the_face_it_reads() {
        // Turned by 0 degrees, the front looks south.
        assert!(faces_front([0, 0, 0], 0.0, 0.0, (0.5, 3.0)));
        assert!(!faces_front([0, 0, 0], 0.0, 0.0, (0.5, -3.0)));
        assert!(faces_front([0, 0, 0], 90.0, 0.0, (-3.0, 0.5)));
        // A wall sign that looks south hangs at the north side of its block.
        assert!(faces_front([0, 0, 0], 0.0, super::WALL_OFFSET, (0.5, 0.2)));
    }
}
