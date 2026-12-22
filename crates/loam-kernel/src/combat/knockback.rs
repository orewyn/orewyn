//! Knockback and Java's table-based sine.

/// The power of the knockback of any hit, before the attacker's extra.
pub const ATTACK_DEFAULT: f64 = 0.4_f32 as f64;

const SCALE: f64 = 10_430.378_350_470_453;

fn table(position: f64) -> f32 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Java: (int)((long)(position) & 65535)"
    )]
    let index = (position as i64 & 65_535) as u32;
    super::living::narrow(libm::sin(f64::from(index) / SCALE))
}

/// Minecraft's sine of an angle in radians.
#[must_use]
pub fn sin(angle: f64) -> f32 {
    if angle >= 0.0 {
        table(angle * SCALE + 0.5)
    } else {
        -table(-angle * SCALE + 0.5)
    }
}

/// Minecraft's cosine of an angle in radians.
#[must_use]
pub fn cos(angle: f64) -> f32 {
    table(angle.abs() * SCALE + 16_384.0 + 0.5)
}

/// Degrees to radians with vanilla's float constant.
pub(super) fn radians(degrees: f32) -> f32 {
    degrees * 0.017_453_292
}

/// Knocks a velocity back. `(x, z)` points from the victim to the source.
/// Returns false when resistance takes all of it. `random` gives numbers in
/// `0..1` and is used only when the source is on top of the victim.
pub fn knockback(
    velocity: &mut [f64; 3],
    on_ground: bool,
    power: f64,
    resistance: f64,
    (mut x, mut z): (f64, f64),
    random: &mut impl FnMut() -> f64,
) -> bool {
    let power = power * (1.0 - resistance.clamp(0.0, 1.0));
    if power <= 0.0 {
        return false;
    }
    // Bounded: a generator that always gives equal numbers must not hang.
    for _ in 0..16 {
        if x * x + z * z >= f64::from(1.0e-5_f32) {
            break;
        }
        x = (random() - random()) * 0.01;
        z = (random() - random()) * 0.01;
    }
    let length = libm::sqrt(x * x + z * z);
    let scale = if length < f64::from(1.0e-5_f32) {
        0.0
    } else {
        power / length
    };
    let [vx, vy, vz] = *velocity;
    let lift = if on_ground {
        (vy / 2.0 + power).min(0.4)
    } else {
        vy
    };
    *velocity = [vx / 2.0 - x * scale, lift, vz / 2.0 - z * scale];
    true
}
