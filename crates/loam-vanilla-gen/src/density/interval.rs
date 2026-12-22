//! Interval arithmetic for [`Bounds`](super::bounds::Bounds). Results are widened where a
//! rounding could leave the interval.

/// The values from `lo` to `hi`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Interval {
    pub(super) lo: f32,
    pub(super) hi: f32,
}

impl Interval {
    pub(super) const ALL: Self = Self {
        lo: f32::NEG_INFINITY,
        hi: f32::INFINITY,
    };
    pub(super) const EMPTY: Self = Self {
        lo: f32::INFINITY,
        hi: f32::NEG_INFINITY,
    };

    pub(super) fn point(v: f32) -> Self {
        if v.is_nan() {
            Self::ALL
        } else {
            Self { lo: v, hi: v }
        }
    }

    fn of(ends: [f32; 4]) -> Self {
        if ends.iter().any(|v| v.is_nan()) {
            return Self::ALL;
        }
        Self {
            lo: ends.into_iter().fold(f32::INFINITY, f32::min),
            hi: ends.into_iter().fold(f32::NEG_INFINITY, f32::max),
        }
    }

    /// Wider by far more than the rounding of an interpolation in `f32`.
    pub(super) fn widened(self) -> Self {
        let margin = |v: f32| v.abs() * 1.0e-5 + 1.0e-6;
        Self {
            lo: self.lo - margin(self.lo),
            hi: self.hi + margin(self.hi),
        }
    }

    pub(super) fn union(self, o: Self) -> Self {
        Self {
            lo: self.lo.min(o.lo),
            hi: self.hi.max(o.hi),
        }
    }

    // `f32` addition, subtraction and multiplication round monotonically, so the rounded
    // ends bound the rounded results.
    pub(super) fn add(self, o: Self) -> Self {
        Self::of([
            self.lo + o.lo,
            self.hi + o.hi,
            self.lo + o.lo,
            self.hi + o.hi,
        ])
    }

    pub(super) fn sub(self, o: Self) -> Self {
        Self::of([
            self.lo - o.hi,
            self.hi - o.lo,
            self.lo - o.hi,
            self.hi - o.lo,
        ])
    }

    pub(super) fn mul(self, o: Self) -> Self {
        Self::of([
            self.lo * o.lo,
            self.lo * o.hi,
            self.hi * o.lo,
            self.hi * o.hi,
        ])
    }

    pub(super) fn min(self, o: Self) -> Self {
        Self {
            lo: self.lo.min(o.lo),
            hi: self.hi.min(o.hi),
        }
    }

    pub(super) fn max(self, o: Self) -> Self {
        Self {
            lo: self.lo.max(o.lo),
            hi: self.hi.max(o.hi),
        }
    }

    /// Through `f`, which never decreases.
    pub(super) fn increasing(self, f: impl Fn(f32) -> f32) -> Self {
        Self::of([f(self.lo), f(self.hi), f(self.lo), f(self.hi)]).widened()
    }

    pub(super) fn abs(self) -> Self {
        let nearest = if self.lo > 0.0 {
            self.lo
        } else if self.hi < 0.0 {
            -self.hi
        } else {
            0.0
        };
        Self {
            lo: nearest,
            hi: self.lo.abs().max(self.hi.abs()),
        }
    }
}
