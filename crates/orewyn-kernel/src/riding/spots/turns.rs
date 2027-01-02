//! Which way is which around a vehicle.

/// The way along x and z to go `yaw` from a box `width` wide, to be clear of it.
pub(super) fn escape(width: f64, rider: f64, yaw: f32) -> [f64; 2] {
    let distance = (width + rider + f64::from(1.0e-5_f32)) / 2.0;
    let (sin, cos) = f64::from(yaw).to_radians().sin_cos();
    let scale = sin.abs().max(cos.abs());
    [-sin * distance / scale, cos * distance / scale]
}

/// The side of the compass that `yaw` looks to, along x and z.
pub(super) fn facing(yaw: f32) -> [i32; 2] {
    #[expect(clippy::cast_possible_truncation, reason = "a quarter turn")]
    let quarter = (f64::from(yaw) / 90.0 + 0.5).floor() as i32;
    [[0, 1], [-1, 0], [0, -1], [1, 0]]
        .into_iter()
        .cycle()
        .nth(usize::try_from(quarter.rem_euclid(4)).unwrap_or(0))
        .unwrap_or([0, 1])
}

pub(super) fn clockwise([x, z]: [i32; 2]) -> [i32; 2] {
    [-z, x]
}

/// The blocks around a vehicle that faces `forward`, in the order that vanilla tries them.
pub(super) fn around(forward: [i32; 2]) -> [[i32; 2]; 8] {
    let [fx, fz] = forward;
    let [rx, rz] = clockwise(forward);
    [
        [rx, rz],
        [-rx, -rz],
        [rx - fx, rz - fz],
        [-rx - fx, -rz - fz],
        [fx + rx, fz + rz],
        [fx - rx, fz - rz],
        [-fx, -fz],
        [fx, fz],
    ]
}
