//! `NoiseStack`: layers of noise, each with a frequency and an amplitude.

use super::Noise;
use crate::vanilla::worldgen::volume::Volume;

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
    /// `NoiseStack.builder()`.
    #[must_use]
    pub fn builder() -> NoiseStackBuilder {
        NoiseStackBuilder { layers: Vec::new() }
    }

    /// The number of layers.
    #[must_use]
    pub fn len(&self) -> usize {
        self.layers.len()
    }

    /// Whether the stack has no layers.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.layers.is_empty()
    }
}

impl Noise for NoiseStack {
    fn bound(&self) -> f32 {
        self.layers
            .iter()
            .filter(|layer| layer.amplitude != 0.0)
            .map(|layer| layer.amplitude.abs() * layer.noise.bound())
            .sum()
    }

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

    fn add_to_volume(
        &self,
        buffer: &mut [f32],
        volume: &Volume,
        xz_scale: f64,
        y_scale: f64,
        amplitude: f32,
    ) {
        for layer in &self.layers {
            let f = layer.frequency;
            layer.noise.add_to_volume(
                buffer,
                volume,
                xz_scale * f,
                y_scale * f,
                amplitude * layer.amplitude,
            );
        }
    }
}

/// `NoiseStack.Builder`.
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

    /// `addStack(stack, frequency, amplitude)`: the layers of `stack`, rescaled.
    #[must_use]
    pub fn add_stack(mut self, stack: NoiseStack, frequency: f64, amplitude: f32) -> Self {
        for layer in stack.layers {
            self.layers.push(Layer {
                noise: layer.noise,
                frequency: layer.frequency * frequency,
                amplitude: layer.amplitude * amplitude,
            });
        }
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
