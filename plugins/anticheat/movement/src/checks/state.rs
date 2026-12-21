//! The rows: `host:player/position` as the host writes it, and the plugin's
//! own `anticheat:movement/state` component.

/// Bytes in a `host:player/position` row.
pub const POSITION_SIZE: usize = 40;
/// Bytes in an `anticheat:movement/state` row.
pub const STATE_SIZE: usize = 64;

/// Where a player is and looks, from one `host:player/position` row: the
/// world handle (8 bytes), x, y and z as `f64`, yaw and pitch as `f32`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sample {
    /// The world handle, as the host wrote it. A change means a world move.
    pub world: [u8; 8],
    /// The position.
    pub pos: [f64; 3],
    /// Yaw, then pitch, in degrees.
    pub rot: [f32; 2],
}

impl Sample {
    /// Reads a position row.
    #[must_use]
    pub fn decode(row: &[u8; POSITION_SIZE]) -> Self {
        Self {
            world: bytes(row, 0),
            pos: [f64_at(row, 8), f64_at(row, 16), f64_at(row, 24)],
            rot: [f32_at(row, 32), f32_at(row, 36)],
        }
    }
}

/// What the plugin remembers about one player between ticks.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct State {
    /// The sample of the last tick.
    pub last: Sample,
    /// The running greatest common step of the pitch changes in this window.
    pub gcd: f32,
    /// Pitch changes in this window.
    pub samples: u16,
    /// Windows in a row whose step no mouse can make.
    pub aim_buffer: u16,
    /// Flags so far, for each check: pitch, speed, aim, fly.
    pub vl: [u16; 4],
    /// The tick of the last alert, to keep alerts from flooding chat.
    pub last_alert: u64,
}

impl State {
    /// A new state that starts from `sample`.
    #[must_use]
    pub fn start(sample: Sample) -> Self {
        Self {
            last: sample,
            ..Self::default()
        }
    }

    /// Reads a state row.
    #[must_use]
    pub fn decode(row: &[u8; STATE_SIZE]) -> Self {
        let mut last_row = [0u8; POSITION_SIZE];
        last_row.copy_from_slice(&row[..POSITION_SIZE]);
        Self {
            last: Sample::decode(&last_row),
            gcd: f32_at(row, 40),
            samples: u16_at(row, 44),
            aim_buffer: u16_at(row, 46),
            vl: [
                u16_at(row, 48),
                u16_at(row, 50),
                u16_at(row, 52),
                u16_at(row, 54),
            ],
            last_alert: u64::from_le_bytes(bytes(row, 56)),
        }
    }

    /// Writes a state row.
    #[must_use]
    pub fn encode(&self) -> [u8; STATE_SIZE] {
        let mut row = [0u8; STATE_SIZE];
        row[0..8].copy_from_slice(&self.last.world);
        for (i, v) in self.last.pos.iter().enumerate() {
            row[8 + i * 8..16 + i * 8].copy_from_slice(&v.to_le_bytes());
        }
        row[32..36].copy_from_slice(&self.last.rot[0].to_le_bytes());
        row[36..40].copy_from_slice(&self.last.rot[1].to_le_bytes());
        row[40..44].copy_from_slice(&self.gcd.to_le_bytes());
        row[44..46].copy_from_slice(&self.samples.to_le_bytes());
        row[46..48].copy_from_slice(&self.aim_buffer.to_le_bytes());
        for (i, v) in self.vl.iter().enumerate() {
            row[48 + i * 2..50 + i * 2].copy_from_slice(&v.to_le_bytes());
        }
        row[56..64].copy_from_slice(&self.last_alert.to_le_bytes());
        row
    }
}

fn bytes<const N: usize>(row: &[u8], at: usize) -> [u8; N] {
    row.get(at..at + N)
        .and_then(|b| b.try_into().ok())
        .unwrap_or([0; N])
}

fn f64_at(row: &[u8], at: usize) -> f64 {
    f64::from_le_bytes(bytes(row, at))
}

fn f32_at(row: &[u8], at: usize) -> f32 {
    f32::from_le_bytes(bytes(row, at))
}

fn u16_at(row: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(bytes(row, at))
}

#[cfg(test)]
// The rows carry the exact bits, so exact comparison is the point.
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn a_state_survives_its_row() {
        let state = State {
            last: Sample {
                world: [1, 2, 3, 4, 5, 6, 7, 8],
                pos: [0.5, 64.0, -12.25],
                rot: [370.0, -45.5],
            },
            gcd: 0.15,
            samples: 7,
            aim_buffer: 2,
            vl: [1, 2, 3, 4],
            last_alert: 12_345,
        };
        assert_eq!(State::decode(&state.encode()), state);
    }

    #[test]
    fn a_position_row_reads_in_the_host_layout() {
        let mut row = [0u8; POSITION_SIZE];
        row[0..8].copy_from_slice(&[9; 8]);
        row[16..24].copy_from_slice(&64.0f64.to_le_bytes());
        row[36..40].copy_from_slice(&30.0f32.to_le_bytes());
        let s = Sample::decode(&row);
        assert_eq!(s.world, [9; 8]);
        assert_eq!(s.pos, [0.0, 64.0, 0.0]);
        assert_eq!(s.rot, [0.0, 30.0]);
    }
}
