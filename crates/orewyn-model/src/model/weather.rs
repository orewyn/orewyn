//! The weather as the kernel tells the edge.

/// What a client is told of the weather.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum WeatherShown {
    /// Rain started or stopped.
    Raining(bool),
    /// How hard it rains, from 0 to 1.
    Rain(f32),
    /// How hard it thunders, from 0 to 1.
    Thunder(f32),
}
