use std::f32::consts::TAU;

use super::smoothing::approach;

/// Exponential one-pole coefficient for a cutoff in Hz.
pub(crate) fn low_pass_coefficient(rate: f32, cutoff: f32) -> f32 {
    1.0 - (-TAU * cutoff / rate).exp()
}

#[derive(Clone, Copy, Default)]
pub(crate) struct OnePole {
    value: f32,
}

impl OnePole {
    pub(crate) fn process(&mut self, input: f32, coefficient: f32) -> f32 {
        approach(&mut self.value, input, coefficient);

        self.value
    }

    pub(crate) fn value(&self) -> f32 {
        self.value
    }
}
