//! What crosses between a plugin and the host for `host:images/render`: the view to draw and
//! the answer.

use crate::world::Vec3;
use crate::world::prelude::{String, Vec};

/// The bytes of a [`View`].
pub const VIEW_BYTES: usize = 56;
/// The most pixels along a side of a picture.
pub const MAX_SIDE: u32 = 1024;
/// The farthest that a camera sees, in blocks.
pub const MAX_DISTANCE: f32 = 256.0;
/// The largest x and z of a camera, in blocks: the world border.
const BORDER: f64 = 30_000_000.0;

/// How rays leave the camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Projection {
    /// From one point, spreading by a vertical field of view in degrees.
    Perspective(f32),
    /// Side by side, over a picture this many blocks high.
    Orthographic(f32),
}

/// One picture to draw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// Where the camera is.
    pub position: Vec3,
    /// Degrees, as a player's: 0 looks south (+z), 90 west.
    pub yaw: f32,
    /// Degrees, -90 (up) to 90 (down).
    pub pitch: f32,
    /// How rays leave the camera.
    pub projection: Projection,
    /// How far the camera sees, in blocks.
    pub distance: f32,
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
    /// The highest y that is drawn. `i32::MAX` cuts nothing.
    pub cut: i32,
}

impl View {
    /// Checks every number against its limit.
    ///
    /// # Errors
    ///
    /// What is out of range.
    pub fn check(&self) -> Result<(), &'static str> {
        let Vec3 { x, y, z } = self.position;
        if ![x, z].iter().all(|v| (-BORDER..=BORDER).contains(v))
            || !(-BORDER..=BORDER).contains(&y)
        {
            return Err("the position is within 30000000 blocks of 0");
        }
        if !self.yaw.is_finite() || !(-90.0..=90.0).contains(&self.pitch) {
            return Err("the yaw is finite and the pitch is -90 to 90");
        }
        match self.projection {
            Projection::Perspective(fov) if !(10.0..=120.0).contains(&fov) => {
                return Err("the field of view is 10 to 120 degrees");
            }
            Projection::Orthographic(span) if !(1.0..=512.0).contains(&span) => {
                return Err("an orthographic picture is 1 to 512 blocks high");
            }
            _ => {}
        }
        if !(1.0..=MAX_DISTANCE).contains(&self.distance) {
            return Err("the distance is 1 to 256 blocks");
        }
        let side = 1..=MAX_SIDE;
        if !side.contains(&self.width) || !side.contains(&self.height) {
            return Err("a side of a picture is 1 to 1024 pixels");
        }
        Ok(())
    }

    /// The [`VIEW_BYTES`] bytes that the contract takes.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let (kind, zoom) = match self.projection {
            Projection::Perspective(fov) => (0_u32, fov),
            Projection::Orthographic(span) => (1, span),
        };
        let mut out = Vec::with_capacity(VIEW_BYTES);
        out.extend(
            <[f64; 3]>::from(self.position)
                .iter()
                .flat_map(|v| v.to_le_bytes()),
        );
        for v in [self.yaw, self.pitch, zoom, self.distance] {
            out.extend(v.to_le_bytes());
        }
        out.extend(self.width.to_le_bytes());
        out.extend(self.height.to_le_bytes());
        out.extend(self.cut.to_le_bytes());
        out.extend(kind.to_le_bytes());
        out
    }

    /// The view that `bytes` hold. `None` is when they are not one. It is not checked.
    #[must_use]
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let (position, rest) = bytes.split_first_chunk::<24>()?;
        let (words, tail) = rest.as_chunks::<4>();
        let ([yaw, pitch, zoom, distance, width, height, cut, kind], []) = (words, tail) else {
            return None;
        };
        let mut at = [0.0; 3];
        for (v, b) in at.iter_mut().zip(position.as_chunks::<8>().0) {
            *v = f64::from_le_bytes(*b);
        }
        let zoom = f32::from_le_bytes(*zoom);
        let projection = match u32::from_le_bytes(*kind) {
            0 => Projection::Perspective(zoom),
            1 => Projection::Orthographic(zoom),
            _ => return None,
        };
        Some(Self {
            position: at.into(),
            yaw: f32::from_le_bytes(*yaw),
            pitch: f32::from_le_bytes(*pitch),
            projection,
            distance: f32::from_le_bytes(*distance),
            width: u32::from_le_bytes(*width),
            height: u32::from_le_bytes(*height),
            cut: i32::from_le_bytes(*cut),
        })
    }
}

/// The answer of a render: the PNG file, or why there is none.
pub type Rendered = Result<Vec<u8>, String>;

/// The bytes of a [`Rendered`] on its way from the host to a plugin. They are a tag (0 picture, 1
/// error), then the PNG file or the message.
#[must_use]
pub fn encode_rendered(answer: &Rendered) -> Vec<u8> {
    let (tag, rest) = match answer {
        Ok(png) => (0, png.as_slice()),
        Err(why) => (1, why.as_bytes()),
    };
    core::iter::once(tag).chain(rest.iter().copied()).collect()
}

/// The answer that `bytes` hold. `None` is when they are not one.
#[must_use]
pub fn decode_rendered(bytes: &[u8]) -> Option<Rendered> {
    let (tag, rest) = bytes.split_first()?;
    match tag {
        0 => Some(Ok(rest.to_vec())),
        1 => core::str::from_utf8(rest).ok().map(|s| Err(s.into())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{Projection, View, decode_rendered, encode_rendered};

    fn view() -> View {
        View {
            position: [1.5, -2.0, 3.0e7].into(),
            yaw: 45.0,
            pitch: 30.0,
            projection: Projection::Orthographic(64.0),
            distance: 128.0,
            width: 320,
            height: 200,
            cut: -12,
        }
    }

    #[test]
    fn a_view_and_an_answer_survive_their_bytes() {
        assert_eq!(View::decode(&view().encode()), Some(view()));
        assert_eq!(View::decode(&[0; 55]), None);
        for answer in [Ok([1, 2].into()), Err("no".into())] {
            assert_eq!(decode_rendered(&encode_rendered(&answer)), Some(answer));
        }
        assert_eq!(decode_rendered(&[]), None);
        assert_eq!(decode_rendered(&[2]), None);
    }

    #[test]
    fn a_view_out_of_its_limits_is_refused() {
        assert_eq!(view().check(), Ok(()));
        let bad = [
            View {
                width: 1025,
                ..view()
            },
            View {
                height: 0,
                ..view()
            },
            View {
                distance: f32::NAN,
                ..view()
            },
            View {
                pitch: 91.0,
                ..view()
            },
            View {
                position: [f64::INFINITY, 0.0, 0.0].into(),
                ..view()
            },
            View {
                projection: Projection::Perspective(180.0),
                ..view()
            },
        ];
        for v in bad {
            assert!(v.check().is_err(), "{v:?}");
        }
    }
}
