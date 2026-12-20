# 0056. Curve fitting and classes

Status: accepted

## Context

The tool must tell how the cost of a stressor grows with its size, on any machine, without a baseline.

## Decision

- The cost at a size is the median over the repeats, minus the cost at size 0 (the instance with no load): the marginal cost.
- Fit `log(cost) = a + b·log(size)` by least squares; `b` is the growth exponent. Report `b` and R².
- Classes: constant or logarithmic if `b < 0.3`; linear if `0.7 ≤ b ≤ 1.3`; quadratic if `b ≥ 1.7`. Between the bands the class is "unclear" and the nearest class is named. A curve above its expected class in `bench/curves.toml` fails.
- The unit cost is the slope of cost against size by least squares through the origin, in the unit of the metric.
- `ponytail:` costs at or below a floor (noise, or zero after the subtraction) are not fitted; such a curve is reported as constant. Upgrade path: confidence intervals from the repeats.
- Property tests classify synthetic constant, logarithmic, linear and quadratic data with seeded noise of ±10%.

## Consequences

A fixed cost cannot hide a curve. Few sizes make the fit coarse, so the gate uses the class bands, not the exponent itself.
