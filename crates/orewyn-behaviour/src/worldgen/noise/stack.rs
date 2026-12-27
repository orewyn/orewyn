//! `NoiseStack`: layers of noise, each with a frequency and an amplitude.

use super::Noise;

/// One layer of a stack.
struct Layer {
    noise: Box<dyn Noise>,
    frequency: f64,
    amplitude: f32,
}

/// `NoiseStack`: the sum of its layers.
pub struct NoiseStack {
    layers: Vec<Layer>,
}

impl NoiseStack {
    /// A builder of a noise stack.
    #[must_use]
    pub fn builder() -> NoiseStackBuilder {
        NoiseStackBuilder { layers: Vec::new() }
    }
}

impl Noise for NoiseStack {
    fn get2(&self, x: f64, y: f64) -> f32 {
        let mut value = 0.0_f32;
        for layer in &self.layers {
            let f = layer.frequency;
            value += layer.amplitude * layer.noise.get2(x * f, y * f);
        }
        value
    }

    fn get3(&self, x: f64, y: f64, z: f64) -> f32 {
        let mut value = 0.0_f32;
        for layer in &self.layers {
            let f = layer.frequency;
            value += layer.amplitude * layer.noise.get3(x * f, y * f, z * f);
        }
        value
    }
}

/// The builder of a noise stack.
pub struct NoiseStackBuilder {
    layers: Vec<Layer>,
}

impl NoiseStackBuilder {
    /// `add(noise, frequency, amplitude)`.
    #[must_use]
    pub fn add(mut self, noise: impl Noise + 'static, frequency: f64, amplitude: f32) -> Self {
        self.layers.push(Layer {
            noise: Box::new(noise),
            frequency,
            amplitude,
        });
        self
    }

    /// `build()`.
    #[must_use]
    pub fn build(self) -> NoiseStack {
        NoiseStack {
            layers: self.layers,
        }
    }
}
