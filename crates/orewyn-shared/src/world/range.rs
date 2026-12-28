//! A range of numbers, such as `3`, `..5`, `5..` or `1..5`.

/// The two ends of a range, such as `2..5`, `..5` or `3..`. A lone number is both ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    /// The least value.
    pub min: Option<f64>,
    /// The greatest value.
    pub max: Option<f64>,
}

impl Range {
    /// Reads `3`, `..5`, `5..` or `1..5`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let number = |t: &str| {
            if t.is_empty() {
                Some(None)
            } else {
                t.parse::<f64>().ok().filter(|v| v.is_finite()).map(Some)
            }
        };
        let (min, max) = match text.split_once("..") {
            Some((min, max)) => (number(min)?, number(max)?),
            None => (number(text)?, number(text)?),
        };
        (min.is_some() || max.is_some()).then_some(Self { min, max })
    }

    /// Whether `value` is inside, both ends included.
    #[must_use]
    pub fn holds(&self, value: f64) -> bool {
        self.min.is_none_or(|m| value >= m) && self.max.is_none_or(|m| value <= m)
    }

    /// [`Self::holds`] for a distance, which is compared by its square as vanilla does.
    #[must_use]
    pub fn holds_squared(&self, squared: f64) -> bool {
        self.min.is_none_or(|m| squared >= m * m) && self.max.is_none_or(|m| squared <= m * m)
    }

    /// Whether an angle in degrees lies in the range, which can go over ±180.
    #[must_use]
    pub fn holds_angle(&self, degrees: f64) -> bool {
        // `f64::rem_euclid` by hand: `core` does not have it.
        let wrap = |d: f64| {
            let r = (d + 180.0) % 360.0;
            if r < 0.0 {
                r + 360.0 - 180.0
            } else {
                r - 180.0
            }
        };
        let (from, to) = (
            wrap(self.min.unwrap_or(0.0)),
            wrap(self.max.unwrap_or(359.0)),
        );
        let angle = wrap(degrees);
        if from > to {
            angle >= from || angle <= to
        } else {
            angle >= from && angle <= to
        }
    }
}
