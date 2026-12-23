# Particle effects

Preview: this API changes before 0.7.3.

`orewyn::kit::fx` builds animated particle effects, and `ctx.show` puts them on a player's screen. It is part of the [kit](kit.md): computing a frame calls no host, so the same tick gives the same frame on every instance, in tests and in replays.

## The parts

| Type | What it is |
|---|---|
| `Particle` | A vanilla name, its options (`Data`) and whether it shows from far away (`forced`) |
| `Layer` | Points, one particle, and modifiers |
| `Effect` | Layers on one timeline, optionally `looping` |
| `Anchor` | Where the effect is drawn: a point, in world axes or facing as a player looks |
| `Frame` | The particles of one tick |
| `Stage` | The effects that are running |

Times are in ticks. Points are relative to the anchor.

## Build an effect

A layer draws its points every tick while it lasts (20 ticks unless you say otherwise). Each modifier returns the layer, so an effect reads as one expression.

```rust
use orewyn::kit::fx::{Anchor, Color, Easing, Effect, Layer, Particle, Track};
use orewyn::kit::geom::Vec3;
use orewyn::kit::patterns::{self, TooMany};

fn shield() -> Result<Effect, TooMany> {
    let up = Vec3::new(0.0, 1.0, 0.0);
    let ball = patterns::sphere(Vec3::new(0.0, 1.0, 0.0), 1.6, 120)?;
    let ring = patterns::circle(Vec3::default(), 1.0, 40)?;
    let grow = Track::new(0.2).to(15, 2.0, Easing::Overshoot);
    Ok(Effect::new()
        .layer(Layer::new(ball, Particle::dust(Color::hex(0x33_ccff), 0.8)).lasts(60).sparse(3).spin(up, 4.0))
        .layer(Layer::new(ring, Particle::new("end_rod")).lasts(15).scale(grow)))
}

let frame = shield()?.frame(0, &Anchor::at(Vec3::new(0.5, 64.0, 0.5)));
# assert!(!frame.is_empty());
# Ok::<(), TooMany>(())
```

| `Layer` method | Effect |
|---|---|
| `delay(t)`, `lasts(t)`, `every(t)` | When the layer draws |
| `shifted(v)`, `path(Track<Vec3>)` | Where it is, over time |
| `scale(Track<f64>)`, `spin(axis, degrees)` | Grow and turn; spins add up |
| `reveal(ticks, easing)`, `tail(n)` | Draw the points in order; keep only the newest: a comet |
| `morph(points, ticks, easing)` | Turn one shape into another |
| `wave(direction, amplitude, wavelength, period)` | A wave along the points |
| `jitter(amount, seed)` | Shake, differently each tick |
| `fly(speed, gravity)` | Sparks: each point flies away from the origin and falls |
| `motion(Motion::Outward(0.2))` | A velocity that the client animates by itself |
| `colors(gradient, ColorBy::Height, scroll)` | A gradient over index, height, radius or age |
| `sparse(n)` | Every `n`th point each tick, in turn: the same look for fewer packets |

`Track::new(value).to(tick, value, easing)` adds keyframes. `Easing` is `Linear`, `In`, `Out`, `InOut`, `Overshoot`, `Bounce` or `Step`.

## Shapes

Any list of points is a shape. [`patterns`](kit.md#particle-patterns) has circles, arcs, lines, polylines, Bézier curves, splines, stars, spirals, hearts, roses, Lissajous figures, lightning, discs, spheres, domes, tori, cones, cylinders, box edges, random clouds, text in the block font (`patterns::text`) and character art (`patterns::art`, one layer for each colour). `patterns::sample(n, |t| ...)` takes any formula.

## Particles with options

| Constructor | Particle |
|---|---|
| `Particle::new("flame")` | Any particle without options |
| `Particle::dust(color, size)` | `dust`; size 0.01 to 4 |
| `Particle::transition(from, to, size)` | `dust_color_transition` |
| `Particle::with("block", Data::Block(state.0))` | `block`, `falling_dust`, `dust_pillar` and others, with `ctx.block_state` |
| `Particle::with(name, Data::...)` | `Tint`, `Spell`, `Amount`, `Delay`, `Trail` |

A name that the client does not know, or that does not take the options given, is left out, and the instance logs a warning. A block state that does not exist fails the call. `item` and `vibration` particles are not supported yet.

## Show it

Keep a `Stage` in your plugin, tick it every tick and show each frame to the players near it:

```rust
use orewyn::kit::fx::{Anchor, Gradient, Stage, presets};
use orewyn::kit::geom::Vec3;
use orewyn::prelude::*;

struct Show {
    stage: Stage,
    players: Vec<(PlayerHandle, Vec3)>,
}

impl Show {
    fn celebrate(&mut self, ctx: &Ctx, at: Vec3) {
        if let Ok(effect) = presets::firework(12.0, &Gradient::rainbow()) {
            self.stage.play(effect, Anchor::at(at), ctx.tick());
        }
    }

    fn tick(&mut self, ctx: &mut Ctx) -> Result<(), Error> {
        for (anchor, frame) in self.stage.tick(ctx.tick()) {
            for (player, position) in &self.players {
                if position.distance(anchor.at) < 48.0 {
                    ctx.show(*player, &frame)?;
                }
            }
        }
        Ok(())
    }
}
# let _ = (Show::celebrate, Show::tick);
# let _ = Show { stage: Stage::new(), players: Vec::new() };
```

`Anchor::facing(at, yaw, pitch)` turns an effect as a player looks, with `+z` forward and `+x` to the right: draw a slash, a beam or a sign in front of a player. `Stage::move_to` makes an effect follow something.

## Presets

`fx::presets` has `magic_circle`, `portal`, `tornado`, `firework`, `shockwave` and `beam`. Each is an ordinary effect: add layers to it, or join two with `Effect::then(delay, other)`.

## Cost

Each particle is one packet. A frame holds at most 8192 particles of at most 64 kinds and counts the rest in `Frame::dropped`; `ctx.show` splits a frame into calls of 2048. To stay cheap, draw with `every` and `sparse`, give moving particles a `Motion` instead of redrawing them, and show effects only to players near them.
