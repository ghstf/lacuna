use serde::Deserialize;

use super::{
    filter::{OnePole, low_pass_coefficient},
    smoothing::{approach, sample_coefficient},
};

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EqParameters {
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub low_cut: f32,
}

impl EqParameters {
    pub(crate) fn continuous(self) -> [(&'static str, f32); 4] {
        [
            ("bass", self.bass),
            ("mid", self.mid),
            ("treble", self.treble),
            ("low_cut", self.low_cut),
        ]
    }
}

/// Complementary three-band EQ and a two-pole Butterworth high-pass.
pub(crate) struct SourceEq {
    rate: f32,
    gains: [f32; 3],
    target_gains: [f32; 3],
    low: OnePole,
    upper: OnePole,
    low_alpha: f32,
    upper_alpha: f32,
    smoothing: f32,
    cut_mix: f32,
    cut_target: f32,
    // Keep coefficients and filter memories in f64 to avoid rounding unstable
    // denominators at very low cutoff frequencies.
    coefficients: [f64; 5],
    current_coefficients: [f64; 5],
    highpass: [f64; 2],
}

impl SourceEq {
    pub(crate) fn new(rate: f32, parameters: EqParameters) -> Self {
        let mut eq = Self {
            rate,
            gains: [1.0; 3],
            target_gains: [1.0; 3],
            low: OnePole::default(),
            upper: OnePole::default(),
            low_alpha: low_pass_coefficient(rate, 180.0),
            upper_alpha: low_pass_coefficient(rate, 3000.0),
            smoothing: sample_coefficient(rate, 0.012),
            cut_mix: 0.0,
            cut_target: 0.0,
            coefficients: [1.0, 0.0, 0.0, 0.0, 0.0],
            current_coefficients: [1.0, 0.0, 0.0, 0.0, 0.0],
            highpass: [0.0; 2],
        };
        eq.configure(parameters);

        eq
    }

    pub(crate) fn configure(&mut self, parameters: EqParameters) {
        // Gain spans −18 to +18 dB, with 0.5 exactly neutral.
        self.target_gains = [parameters.bass, parameters.mid, parameters.treble]
            .map(|value| 10.0_f32.powf((value - 0.5) * 36.0 / 20.0));
        self.cut_target = f32::from(parameters.low_cut > 0.0001);

        // Bilinear-transform coefficients for a 20–700 Hz Butterworth high-pass.
        let hz = 20.0 * 35.0_f64.powf(f64::from(parameters.low_cut));
        let rate = f64::from(self.rate);
        let k = (std::f64::consts::PI * hz.min(rate * 0.4) / rate).tan();
        let norm = (1.0 + std::f64::consts::SQRT_2 * k + k * k).recip();
        self.coefficients = [
            norm,
            -2.0 * norm,
            norm,
            2.0 * (k * k - 1.0) * norm,
            (1.0 - std::f64::consts::SQRT_2 * k + k * k) * norm,
        ];
    }

    pub(crate) fn sample(&mut self, input: f32) -> f32 {
        for (gain, target) in self.gains.iter_mut().zip(self.target_gains) {
            approach(gain, target, self.smoothing);
        }

        let low = self.low.process(input, self.low_alpha);
        let upper = self.upper.process(input, self.upper_alpha);
        // Complementary bands leave the signal exactly unchanged at neutral gains.
        let shaped = input
            + low * (self.gains[0] - 1.0)
            + (upper - low) * (self.gains[1] - 1.0)
            + (input - upper) * (self.gains[2] - 1.0);

        for (current, target) in self.current_coefficients.iter_mut().zip(self.coefficients) {
            *current += (target - *current) * f64::from(self.smoothing);
        }

        // Transposed direct form II keeps only two high-pass state values.
        let [b0, b1, b2, a1, a2] = self.current_coefficients;
        let input = f64::from(shaped);
        let cut = b0 * input + self.highpass[0];
        self.highpass[0] = b1 * input - a1 * cut + self.highpass[1];
        self.highpass[1] = b2 * input - a2 * cut;
        approach(&mut self.cut_mix, self.cut_target, self.smoothing);

        shaped + (cut as f32 - shaped) * self.cut_mix
    }
}
