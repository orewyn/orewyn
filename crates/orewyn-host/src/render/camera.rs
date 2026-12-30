//! Where the ray of each pixel starts and which way it goes.

use orewyn_shared::world::images::{Projection, View};

/// A point or a direction.
pub(super) type Vector = [f64; 3];

/// The camera of one view.
pub(super) struct Camera {
    position: Vector,
    forward: Vector,
    right: Vector,
    up: Vector,
    /// Half the height of the picture, at distance 1 for a perspective camera and in blocks
    /// for an orthographic one.
    half: f64,
    perspective: bool,
    size: (f64, f64),
}

fn add(a: Vector, b: Vector, times: f64) -> Vector {
    let ([ax, ay, az], [bx, by, bz]) = (a, b);
    [ax + bx * times, ay + by * times, az + bz * times]
}

impl Camera {
    pub(super) fn of(view: &View) -> Self {
        let (sy, cy) = f64::from(view.yaw).to_radians().sin_cos();
        let (sp, cp) = f64::from(view.pitch).to_radians().sin_cos();
        let (half, perspective) = match view.projection {
            Projection::Perspective(fov) => ((f64::from(fov).to_radians() / 2.0).tan(), true),
            Projection::Orthographic(span) => (f64::from(span) / 2.0, false),
        };
        Self {
            position: view.position.into(),
            forward: [-sy * cp, -sp, cy * cp],
            right: [-cy, 0.0, -sy],
            up: [-sy * sp, cp, cy * sp],
            half,
            perspective,
            size: (f64::from(view.width), f64::from(view.height)),
        }
    }

    /// The start and the unit direction of the ray through the middle of a pixel.
    pub(super) fn ray(&self, column: u32, row: u32) -> (Vector, Vector) {
        let (width, height) = self.size;
        let x = (2.0 * (f64::from(column) + 0.5) - width) / height * self.half;
        let y = (height - 2.0 * (f64::from(row) + 0.5)) / height * self.half;
        let aside = add(add([0.0; 3], self.right, x), self.up, y);
        if !self.perspective {
            return (add(self.position, aside, 1.0), self.forward);
        }
        let towards = add(self.forward, aside, 1.0);
        let length = towards.iter().map(|v| v * v).sum::<f64>().sqrt();
        (self.position, towards.map(|v| v / length))
    }
}

#[cfg(test)]
mod tests {
    use orewyn_shared::world::images::{Projection, View};

    use super::Camera;

    #[test]
    fn yaw_and_pitch_are_those_of_a_player() {
        let view = |yaw, pitch| View {
            position: [0.0; 3].into(),
            yaw,
            pitch,
            projection: Projection::Perspective(70.0),
            distance: 64.0,
            width: 1,
            height: 1,
            cut: i32::MAX,
        };
        for (yaw, pitch, want) in [
            (0.0, 0.0, [0.0, 0.0, 1.0]),
            (90.0, 0.0, [-1.0, 0.0, 0.0]),
            (0.0, 90.0, [0.0, -1.0, 0.0]),
        ] {
            let (_, got) = Camera::of(&view(yaw, pitch)).ray(0, 0);
            assert!(
                got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-9),
                "{yaw} {pitch}: {got:?}"
            );
        }
    }
}
