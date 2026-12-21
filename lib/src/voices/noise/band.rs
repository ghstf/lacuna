use std::f32::consts::PI;

#[derive(Clone, Copy)]
pub(super) struct Band {
    integral_1: f32,
    integral_2: f32,
    g: f32,
}

impl Band {
    pub(super) fn new(rate: f32, hz: f32) -> Self {
        // Prewarp the cutoff for trapezoidal integration, safely below Nyquist.
        Self {
            integral_1: 0.0,
            integral_2: 0.0,
            g: (PI * hz.min(rate * 0.4) / rate).tan(),
        }
    }

    pub(super) fn process(&mut self, input: f32) -> f32 {
        // State-variable band-pass with a fixed damping factor of 0.65.
        let g = self.g;
        let band = (self.integral_1 + g * (input - self.integral_2)) / (1.0 + g * (0.65 + g));
        let low = self.integral_2 + g * band;
        self.integral_1 = 2.0 * band - self.integral_1;
        self.integral_2 = 2.0 * low - self.integral_2;

        band
    }
}
