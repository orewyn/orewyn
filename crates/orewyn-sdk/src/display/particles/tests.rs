//! The wire form of a frame.

use super::*;
#[test]
fn a_frame_over_one_call_is_split_and_an_empty_one_makes_none() {
    let mut frame = Frame::new();
    assert_eq!(calls(&frame).count(), 0);
    let dust = Particle::dust(Rgb(255, 255, 255), 1.0);
    for _ in 0..=CALL {
        frame.push(&dust, Vec3::default(), Vec3::default());
    }
    let sizes: Vec<usize> = calls(&frame).map(|c| c.len()).collect();
    // Origin, count, one dust style (name, force, tag, colour, size), dots.
    let head = 24 + 1 + (1 + 4 + 1 + 1 + 8);
    assert_eq!(sizes, [head + CALL * 25, head + 25]);
}
