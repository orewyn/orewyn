//! A range of a selector option: `3`, `..5`, `5..` or `1..5`.

/// Both ends are inclusive.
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

    /// Whether `value` lies in the range.
    #[must_use]
    pub fn holds(&self, value: f64) -> bool {
        self.min.is_none_or(|m| value >= m) && self.max.is_none_or(|m| value <= m)
    }

    /// [`Self::holds`] for a distance, which is compared by its square as vanilla does.
    #[must_use]
    pub fn holds_squared(&self, squared: f64) -> bool {
        self.min.is_none_or(|m| squared >= m * m) && self.max.is_none_or(|m| squared <= m * m)
    }

    /// Whether an angle in degrees lies in the range, which may go over ±180.
    #[must_use]
    pub fn holds_angle(&self, degrees: f64) -> bool {
        let wrap = |d: f64| (d + 180.0).rem_euclid(360.0) - 180.0;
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
