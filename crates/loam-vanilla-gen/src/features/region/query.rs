//! Block queries and marks that several features share.

use super::Region;
use crate::features::predicate::Dir;
use crate::features::registry::flag;

impl Region {
    /// `isFaceSturdy(level, pos, face)`.
    #[must_use]
    pub fn is_sturdy(&self, pos: [i32; 3], face: Dir) -> bool {
        let at = Dir::ALL.iter().position(|d| *d == face).unwrap_or(0) as u32;
        self.has(pos[0], pos[1], pos[2], 1 << (flag::STURDY_SHIFT + at))
    }

    /// `Feature.markAboveForPostProcessing`: up to two blocks above, until air.
    pub fn mark_above(&mut self, pos: [i32; 3]) {
        for dy in 1..=2 {
            if self.is_air(pos[0], pos[1] + dy, pos[2]) {
                return;
            }
            self.mark(pos[0], pos[1] + dy, pos[2]);
        }
    }
}
