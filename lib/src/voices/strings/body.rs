use std::f32::consts::{PI, TAU};

pub(super) struct Resonance {
    a: f32,
    b: f32,
    gain: f32,
    previous: [f32; 2],
}

impl Resonance {
    pub(super) fn new(rate: f32, hz: f32) -> Self {
        // A damped pair of poles produces a body resonance with 65 Hz bandwidth.
        let radius = (-PI * 65.0 / rate).exp();

        Self {
            a: 2.0 * radius * (TAU * hz / rate).cos(),
            b: radius * radius,
            gain: (1.0 - radius) * 0.5,
            previous: [0.0; 2],
        }
    }

    pub(super) fn sample(&mut self, input: f32) -> f32 {
        let output = self.gain * input + self.a * self.previous[0] - self.b * self.previous[1];
        self.previous = [output, self.previous[0]];

        output
    }
}
