//! Growth curves: a least-squares fit of `log(cost) = a + b·log(size)`
//! ([ADR-0049](../../../docs/adr/ADR-0049-curve-fitting-and-classes.md)).

use std::fmt;

use serde::{Deserialize, Serialize};

/// A growth class, in order of growth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Class {
    /// Constant or logarithmic: the exponent is under 0.3.
    Constant,
    /// Linear: the exponent is between 0.7 and 1.3.
    Linear,
    /// Quadratic: the exponent is 1.7 or more.
    Quadratic,
}

impl fmt::Display for Class {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Constant => "constant",
            Self::Linear => "linear",
            Self::Quadratic => "quadratic",
        })
    }
}

/// A class and whether the exponent fell between the bands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Classified {
    /// The class, or the nearest one when `unclear`.
    pub class: Class,
    /// Whether the exponent is between the bands.
    pub unclear: bool,
}

impl Classified {
    /// The class that the gate votes with: an exponent between two bands counts as the lower
    /// class, because short time windows are noisy and the exact counters catch real growth
    /// ([ADR-0051](../../../docs/adr/ADR-0051-the-bench-gate-in-the-commit-checks.md)).
    #[must_use]
    pub const fn lenient(self) -> Class {
        match (self.class, self.unclear) {
            (Class::Quadratic, true) => Class::Linear,
            (Class::Linear, true) => Class::Constant,
            (class, _) => class,
        }
    }
}

impl fmt::Display for Classified {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.unclear {
            write!(f, "unclear (nearest {})", self.class)
        } else {
            self.class.fmt(f)
        }
    }
}

/// Puts an exponent in a class.
#[must_use]
pub fn classify(b: f64) -> Classified {
    let (class, unclear) = if b < 0.3 {
        (Class::Constant, false)
    } else if b < 0.7 {
        (
            if b < 0.5 {
                Class::Constant
            } else {
                Class::Linear
            },
            true,
        )
    } else if b <= 1.3 {
        (Class::Linear, false)
    } else if b < 1.7 {
        (
            if b < 1.5 {
                Class::Linear
            } else {
                Class::Quadratic
            },
            true,
        )
    } else {
        (Class::Quadratic, false)
    };
    Classified { class, unclear }
}

/// The result of a fit.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Fit {
    /// The growth exponent `b`.
    pub exponent: f64,
    /// The intercept `a`.
    pub intercept: f64,
    /// The coefficient of determination.
    pub r2: f64,
}

/// Fits `(size, cost)` points. Points with a size or cost of 0 or less are
/// left out. Returns `None` for fewer than two points or equal sizes.
#[must_use]
pub fn fit(points: &[(f64, f64)]) -> Option<Fit> {
    let logs: Vec<(f64, f64)> = points
        .iter()
        .filter(|(x, y)| *x > 0.0 && *y > 0.0)
        .map(|(x, y)| (x.ln(), y.ln()))
        .collect();
    if logs.len() < 2 {
        return None;
    }
    let n = logs.len() as f64;
    let (mx, my) = (
        logs.iter().map(|p| p.0).sum::<f64>() / n,
        logs.iter().map(|p| p.1).sum::<f64>() / n,
    );
    let sxx: f64 = logs.iter().map(|p| (p.0 - mx).powi(2)).sum();
    let sxy: f64 = logs.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    let syy: f64 = logs.iter().map(|p| (p.1 - my).powi(2)).sum();
    if sxx == 0.0 {
        return None;
    }
    let b = sxy / sxx;
    let r2 = if syy == 0.0 {
        1.0
    } else {
        (sxy * sxy) / (sxx * syy)
    };
    Some(Fit {
        exponent: b,
        intercept: my - b * mx,
        r2,
    })
}

/// The slope of cost against units, by least squares through the origin.
#[must_use]
pub fn unit_cost(points: &[(f64, f64)]) -> f64 {
    let sxy: f64 = points.iter().map(|(x, y)| x * y).sum();
    let sxx: f64 = points.iter().map(|(x, _)| x * x).sum();
    if sxx == 0.0 { 0.0 } else { sxy / sxx }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::tools::bench::rng::SplitMix64;

    const SIZES: [f64; 7] = [16.0, 32.0, 64.0, 128.0, 256.0, 512.0, 1024.0];

    /// Costs of `shape` at the sizes, each off by up to ±10%.
    fn noisy(seed: u64, shape: impl Fn(f64) -> f64) -> Vec<(f64, f64)> {
        let mut rng = SplitMix64::new(seed);
        SIZES
            .iter()
            .map(|s| (*s, shape(*s) * (0.9 + 0.2 * rng.unit())))
            .collect()
    }

    fn class_of(points: &[(f64, f64)]) -> Classified {
        classify(fit(points).unwrap().exponent)
    }

    #[test]
    fn an_exponent_between_bands_votes_for_the_lower_class() {
        assert_eq!(classify(1.66).lenient(), Class::Linear);
        assert_eq!(classify(0.6).lenient(), Class::Constant);
        assert_eq!(classify(1.75).lenient(), Class::Quadratic);
        assert_eq!(classify(1.0).lenient(), Class::Linear);
    }

    proptest! {
        #[test]
        fn constant_data_is_constant(seed in any::<u64>(), c in 0.5f64..500.0) {
            prop_assert_eq!(class_of(&noisy(seed, |_| c)), Classified { class: Class::Constant, unclear: false });
        }

        #[test]
        fn logarithmic_data_is_constant_or_logarithmic(seed in any::<u64>(), c in 0.5f64..50.0) {
            prop_assert_eq!(class_of(&noisy(seed, |s| c * s.ln())), Classified { class: Class::Constant, unclear: false });
        }

        #[test]
        fn linear_data_is_linear(seed in any::<u64>(), c in 0.01f64..50.0) {
            prop_assert_eq!(class_of(&noisy(seed, |s| c * s)), Classified { class: Class::Linear, unclear: false });
        }

        #[test]
        fn quadratic_data_is_quadratic(seed in any::<u64>(), c in 0.001f64..5.0) {
            prop_assert_eq!(class_of(&noisy(seed, |s| c * s * s)), Classified { class: Class::Quadratic, unclear: false });
        }
    }

    #[test]
    fn between_the_bands_the_nearest_class_is_named() {
        assert_eq!(
            classify(0.5),
            Classified {
                class: Class::Linear,
                unclear: true
            }
        );
        assert_eq!(
            classify(0.4),
            Classified {
                class: Class::Constant,
                unclear: true
            }
        );
        assert_eq!(
            classify(1.6),
            Classified {
                class: Class::Quadratic,
                unclear: true
            }
        );
    }

    #[test]
    fn the_unit_cost_is_the_slope() {
        let pts: Vec<(f64, f64)> = SIZES.iter().map(|s| (*s, 3.0 * s)).collect();
        assert!((unit_cost(&pts) - 3.0).abs() < 1e-9);
        let fit = fit(&pts).unwrap();
        assert!((fit.exponent - 1.0).abs() < 1e-9 && (fit.r2 - 1.0).abs() < 1e-9);
    }
}
