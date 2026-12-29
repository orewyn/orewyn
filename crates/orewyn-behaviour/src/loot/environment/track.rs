//! The track of a float attribute in a timeline: vanilla's `KeyframeTrackSampler`.

use serde_json::Value;

use super::modifier::{Argument, Modifier, lerp};
use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::json::{self, Fields};

/// How the value moves from one keyframe to the next. Vanilla's timelines use these three.
#[derive(Clone, Copy, Debug)]
enum Ease {
    Constant,
    Linear,
    CubicBezier([f32; 4]),
}

/// A track with its modifier.
#[derive(Debug)]
pub(crate) struct Track {
    modifier: Modifier,
    ease: Ease,
    /// The keyframes in the order of their ticks.
    frames: Vec<(i64, Argument)>,
}

impl Track {
    pub(crate) fn parse(value: &Value, at: &str) -> Result<Self, LootError> {
        let mut fields = Fields::new(value, at)?;
        let modifier = fields.take("modifier").map(|m| Modifier::parse(m, at));
        let ease = fields.take("ease").map(|e| Ease::parse(e, at));
        let frame = |value: &Value| {
            let mut frame = Fields::new(value, at)?;
            let ticks = i64::from(json::int(frame.req("ticks")?, at)?);
            let argument = Argument::parse(frame.req("value")?, at)?;
            frame.finish()?;
            Ok((ticks, argument))
        };
        let frames = json::array(fields.req("keyframes")?, at)?;
        let frames: Vec<_> = frames.iter().map(frame).collect::<Result<_, LootError>>()?;
        fields.finish()?;
        if frames.is_empty() || !frames.is_sorted_by_key(|f| f.0) {
            return Err(LootError::invalid(at, "the keyframes are not in order"));
        }
        Ok(Self {
            modifier: modifier.transpose()?.unwrap_or_default(),
            ease: ease.transpose()?.unwrap_or(Ease::Linear),
            frames,
        })
    }

    /// What the track does to `subject` at `time` ticks of its clock.
    pub(crate) fn apply(&self, subject: f32, time: u64, period: Option<i64>) -> f32 {
        self.modifier.apply(subject, self.sample(time, period))
    }

    fn sample(&self, time: u64, period: Option<i64>) -> Argument {
        let time = i64::try_from(time).unwrap_or(i64::MAX);
        let time = period.map_or(time, |p| time.rem_euclid(p));
        let (Some(&first), Some(&last)) = (self.frames.first(), self.frames.last()) else {
            return Argument {
                value: 0.0,
                alpha: 1.0,
            };
        };
        if self.frames.len() == 1 {
            return first.1;
        }
        let before = period.map(|p| ((last.0 - p, last.1), first));
        let after = period.map(|p| (last, (first.0 + p, first.1)));
        let between = self.frames.windows(2).map(|w| (w[0], w[1]));
        let mut segments = before.into_iter().chain(between).chain(after);
        let found = segments.find(|(_, to)| time < to.0);
        let Some((from, to)) = found else {
            return last.1;
        };
        if time <= from.0 {
            return from.1;
        }
        #[expect(clippy::cast_precision_loss, reason = "Java's cast of ticks to float")]
        let part = (time - from.0) as f32 / (to.0 - from.0) as f32;
        from.1.lerp(self.ease.apply(part), to.1)
    }
}

impl Ease {
    fn parse(value: &Value, at: &str) -> Result<Self, LootError> {
        if let Some(name) = value.as_str() {
            return match name {
                "constant" => Ok(Self::Constant),
                "linear" => Ok(Self::Linear),
                other => Err(LootError::unsupported(at, "ease", other)),
            };
        }
        let mut fields = Fields::new(value, at)?;
        let controls = json::array(fields.req("cubic_bezier")?, at)?;
        fields.finish()?;
        let controls: Vec<f32> = controls
            .iter()
            .map(|c| json::float(c, at))
            .collect::<Result<_, _>>()?;
        let controls = controls.try_into();
        controls
            .map(Self::CubicBezier)
            .map_err(|_| LootError::invalid(at, "`cubic_bezier` has four numbers"))
    }

    fn apply(self, x: f32) -> f32 {
        match self {
            Self::Constant => 0.0,
            Self::Linear => x,
            Self::CubicBezier([x1, y1, x2, y2]) => {
                let (across, up) = (Curve::of(x1, x2), Curve::of(y1, y2));
                up.sample(across.solve(x))
            }
        }
    }
}

/// One coordinate of a Bézier curve from 0 to 1, as a polynomial.
struct Curve {
    a: f32,
    b: f32,
    c: f32,
}

impl Curve {
    fn of(first: f32, second: f32) -> Self {
        Self {
            a: 3.0 * first - 3.0 * second + 1.0,
            b: -6.0 * first + 3.0 * second,
            c: 3.0 * first,
        }
    }

    fn sample(&self, t: f32) -> f32 {
        ((self.a * t + self.b) * t + self.c) * t
    }

    /// Where the curve is at `x`: by Newton's method, then by halving.
    fn solve(&self, x: f32) -> f32 {
        let mut t = x;
        for _ in 0..4 {
            let error = self.sample(t) - x;
            if error.abs() < 1.0e-5 {
                return t;
            }
            let gradient = (3.0 * self.a * t + 2.0 * self.b) * t + self.c;
            if gradient < 1.0e-5 {
                break;
            }
            t -= (error / gradient).clamp(-0.25, 0.25);
        }
        let (mut low, mut high) = (0.0_f32, 1.0_f32);
        while low < high {
            let error = self.sample(t) - x;
            if error.abs() < 1.0e-5 {
                return t;
            }
            if error < 0.0 {
                low = t;
            } else {
                high = t;
            }
            t = lerp(0.5, low, high);
        }
        t
    }
}
