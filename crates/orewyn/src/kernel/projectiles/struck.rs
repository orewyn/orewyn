//! What a flight can meet.

/// A block that a flight met, and the point on its face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Struck {
    /// The block.
    pub block: [i32; 3],
    /// Where the way met it.
    pub point: [f64; 3],
}

impl Struck {
    /// The block beyond `point` along the way from `from`.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a block coordinate; saturates"
    )]
    pub(super) fn at(from: [f64; 3], point: [f64; 3]) -> Self {
        let block = [0, 1, 2].map(|a| {
            let beyond = (point[a] - from[a]).signum() * 1.0e-7;
            (point[a] + beyond).floor() as i32
        });
        Self { block, point }
    }

    /// The block before the face that a way at `velocity` met.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a block coordinate; saturates"
    )]
    pub(super) fn before(&self, velocity: [f64; 3]) -> [i32; 3] {
        let mut face =
            [0, 1, 2].map(|a| (self.point[a] - velocity[a].signum() * 1.0e-7).floor() as i32);
        // ponytail: a face inside its block, as the top of a campfire, is taken to be the
        // one that the thing flew at most; upgrade path: the clip tells the face.
        if face == self.block {
            let axis = (0..3).max_by(|&a, &b| velocity[a].abs().total_cmp(&velocity[b].abs()));
            let axis = axis.unwrap_or(1);
            if let Some(v) = face.get_mut(axis) {
                *v -= if velocity[axis] > 0.0 { 1 } else { -1 };
            }
        }
        face
    }
}

/// What a flight met. The flight's position is where that left it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hit {
    /// A block.
    Block(Struck),
    /// The entity of this index among the targets.
    Entity(usize),
}
