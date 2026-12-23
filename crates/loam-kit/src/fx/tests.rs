#![allow(clippy::float_cmp, reason = "exact values")]

use alloc::vec;
use alloc::vec::Vec;

use proptest::prelude::*;

use super::*;
use crate::geom::Vec3;
use crate::patterns;

fn close(a: Vec3, b: Vec3) -> bool {
    a.distance(b) < 1e-9
}

fn one(layer: Layer, age: u32) -> Vec<Vec3> {
    let frame = Effect::new().layer(layer).frame(age, &Anchor::default());
    frame.dots().iter().map(|d| d.at).collect()
}

fn line() -> Vec<Vec3> {
    (0..10).map(|i| Vec3::new(f64::from(i), 0.0, 0.0)).collect()
}

fn flame(points: Vec<Vec3>) -> Layer {
    Layer::new(points, Particle::new("flame"))
}

#[test]
fn a_layer_draws_from_its_delay_until_it_ends() {
    let layer = flame(line()).delay(5).lasts(10).every(3);
    assert!(one(layer.clone(), 4).is_empty());
    assert_eq!(one(layer.clone(), 5).len(), 10);
    assert!(one(layer.clone(), 6).is_empty());
    assert_eq!(one(layer.clone(), 8).len(), 10);
    assert!(one(layer, 17).is_empty());
}

#[test]
fn reveal_draws_in_order_and_a_tail_keeps_the_newest() {
    let layer = flame(line()).reveal(10, Easing::Linear);
    assert_eq!(one(layer.clone(), 2).len(), 3);
    let tail = one(layer.tail(2), 6);
    assert_eq!(tail, [Vec3::new(5.0, 0.0, 0.0), Vec3::new(6.0, 0.0, 0.0)]);
}

#[test]
fn sparse_covers_every_point_over_its_turns() {
    let layer = flame(line()).sparse(3);
    let mut seen: Vec<f64> = (0..3)
        .flat_map(|t| one(layer.clone(), t))
        .map(|p| p.x)
        .collect();
    seen.sort_by(f64::total_cmp);
    assert_eq!(seen, line().iter().map(|p| p.x).collect::<Vec<_>>());
}

#[test]
fn spin_scale_and_path_compose() {
    let layer = flame(vec![Vec3::new(1.0, 0.0, 0.0)])
        .spin(Vec3::new(0.0, 1.0, 0.0), 9.0)
        .scale(Track::new(2.0))
        .shifted(Vec3::new(0.0, 5.0, 0.0));
    // A quarter turn about +y takes +x to -z.
    assert!(close(one(layer, 10)[0], Vec3::new(0.0, 5.0, -2.0)));
}

#[test]
fn morph_and_fly_move_points() {
    let morph =
        flame(vec![Vec3::default()]).morph(vec![Vec3::new(4.0, 0.0, 0.0)], 4, Easing::Linear);
    assert!(close(one(morph, 1)[0], Vec3::new(1.0, 0.0, 0.0)));
    let fly = flame(vec![Vec3::new(1.0, 0.0, 0.0)]).fly(0.5, 0.1);
    assert!(close(one(fly, 10)[0], Vec3::new(5.0, -5.0, 0.0)));
}

#[test]
fn a_facing_anchor_turns_the_effect_as_a_player_looks() {
    let ahead = Vec3::new(0.0, 0.0, 1.0);
    let right = Vec3::new(1.0, 0.0, 0.0);
    let south = Anchor::facing(Vec3::default(), 0.0, 0.0);
    assert!(close(south.point(ahead), ahead));
    assert!(close(south.point(right), Vec3::new(-1.0, 0.0, 0.0)));
    let west = Anchor::facing(Vec3::default(), 90.0, 0.0);
    assert!(close(west.point(ahead), Vec3::new(-1.0, 0.0, 0.0)));
    let down = Anchor::facing(Vec3::default(), 0.0, 90.0);
    assert!(close(down.point(ahead), Vec3::new(0.0, -1.0, 0.0)));
}

#[test]
fn a_gradient_colors_by_index_with_few_styles() {
    let points = patterns::circle(Vec3::default(), 3.0, 500).unwrap_or_default();
    let layer = Layer::new(points, Particle::dust(Color::WHITE, 1.0)).colors(
        Gradient::rainbow(),
        ColorBy::Index,
        0.01,
    );
    let frame = Effect::new().layer(layer).frame(3, &Anchor::default());
    assert_eq!((frame.dots().len(), frame.dropped()), (500, 0));
    assert!(frame.styles().len() > 1);
    assert!(frame.styles().len() <= Gradient::STEPS as usize + 1);
}

#[test]
fn a_frame_counts_what_does_not_fit() {
    let mut frame = Frame::new();
    for i in 0..MAX_STYLES + 2 {
        let color = Color::hex(u32::try_from(i).unwrap_or(0));
        frame.push(
            &Particle::dust(color, 1.0),
            Vec3::default(),
            Vec3::default(),
        );
    }
    frame.push(
        &Particle::new("flame"),
        Vec3::new(f64::NAN, 0.0, 0.0),
        Vec3::default(),
    );
    assert_eq!((frame.dots().len(), frame.dropped()), (MAX_STYLES, 3));
}

#[test]
fn a_stage_removes_effects_that_are_over_and_keeps_loops() {
    let mut stage = Stage::new();
    let short = Effect::new().layer(flame(line()).lasts(2));
    let looped = short.clone().looping(5);
    let a = stage.play(short, Anchor::default(), 100);
    let b = stage.play(looped, Anchor::default(), 100);
    assert_eq!(stage.tick(101).len(), 2);
    assert!(stage.tick(102).is_empty());
    assert_eq!(a.map(|id| stage.is_playing(id)), Some(false));
    assert_eq!(stage.tick(105).len(), 1);
    if let Some(id) = b {
        stage.stop(id);
    }
    assert!(stage.tick(110).is_empty());
}

#[test]
fn every_preset_draws_the_same_frames_twice() {
    let rainbow = Gradient::rainbow;
    let all = [
        presets::magic_circle(3.0, rainbow()),
        presets::tornado(5.0),
        presets::portal(2.0, rainbow()),
        presets::firework(10.0, rainbow()),
        presets::shockwave(6.0, 20, Particle::new("flame")),
        presets::beam(Vec3::new(0.0, 0.0, 10.0), 20, rainbow()),
    ];
    let anchor = Anchor::facing(Vec3::new(0.5, 65.0, 0.5), 33.0, 10.0);
    for effect in all.into_iter().map(Result::unwrap_or_default) {
        let drawn = (0..50)
            .map(|t| effect.frame(t, &anchor).dots().len())
            .sum::<usize>();
        assert!(drawn > 0);
        for t in [0, 7, 21, 45] {
            let frame = effect.frame(t, &anchor);
            assert_eq!(frame, effect.frame(t, &anchor));
            assert_eq!(frame.dropped(), 0);
        }
    }
}

#[test]
fn the_curves_start_and_end_where_they_should() {
    let (a, b) = (Vec3::default(), Vec3::new(4.0, 2.0, 0.0));
    for curve in [
        patterns::bezier(&[a, Vec3::new(0.0, 5.0, 0.0), b], 9),
        patterns::spline(&[a, Vec3::new(1.0, 1.0, 1.0), b], 4),
        patterns::lightning(a, b, 3, 0.5, 0.25, 7),
    ] {
        let curve = curve.unwrap_or_default();
        assert!(curve.first().is_some_and(|p| close(*p, a)));
        assert!(curve.last().is_some_and(|p| close(*p, b)));
    }
}

#[test]
fn art_layers_of_one_picture_line_up() {
    let rows = ["#.o"];
    let hash = patterns::art(&rows, "#", 1.0).unwrap_or_default();
    let ring = patterns::art(&rows, "o", 1.0).unwrap_or_default();
    assert_eq!((hash[0].x, ring[0].x), (-1.0, 1.0));
}

proptest! {
    #[test]
    fn any_layer_gives_a_bounded_finite_frame(
        age in any::<u32>(), sparse in any::<u32>(), every in any::<u32>(),
        ticks in any::<u32>(), speed in any::<f64>(), tail in any::<usize>(),
    ) {
        let layer = flame(line())
            .lasts(u32::MAX).sparse(sparse).every(every)
            .reveal(ticks, Easing::Bounce).tail(tail).fly(speed, speed);
        let frame = Effect::new().layer(layer).frame(age, &Anchor::default());
        prop_assert!(frame.dots().len() <= 10);
        prop_assert!(frame.dots().iter().all(|d| d.at.x.is_finite() && d.at.y.is_finite()));
    }
}
