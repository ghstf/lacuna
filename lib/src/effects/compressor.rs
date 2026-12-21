use serde::Deserialize;

use crate::dsp::{
    filter::low_pass_coefficient,
    smoothing::{approach, sample_coefficient},
};

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompressorParameters {
    pub squash: f32,
    pub tone: f32,
    pub duck: f32,
}

pub struct Compressor {
    parameters: CompressorParameters,
    low: [f32; 2],
    envelope: f32,
    gain: f32,
    attack: f32,
    release: f32,
    duck_attack: f32,
    duck_release: f32,
    crossover: f32,
}

impl Compressor {
    pub fn new(sample_rate: u32, parameters: CompressorParameters) -> Self {
        let rate = sample_rate as f32;
        let coefficient = |seconds: f32| sample_coefficient(rate, seconds);

        Self {
            parameters,
            low: [0.0; 2],
            envelope: 0.0,
            gain: 1.0,
            // Fast compression attack and slower recovery retain musical dynamics.
            attack: coefficient(0.0014),
            release: coefficient(0.115),
            duck_attack: coefficient(0.001),
            duck_release: coefficient(0.055),
            crossover: low_pass_coefficient(rate, 720.0),
        }
    }

    pub fn sample(&mut self, instruments: [f32; 2], drums: [f32; 2], key: f32) -> [f32; 2] {
        let p = self.parameters;
        let key = key.clamp(0.0, 1.0);
        let speed = if key > self.envelope {
            self.duck_attack
        } else {
            self.duck_release
        };
        approach(&mut self.envelope, key, speed);

        // Full duck depth attenuates instruments by up to 6 dB at a full-scale key.
        let duck = 10.0_f32.powf(-6.0 * p.duck * self.envelope / 20.0);
        let tilt = (p.tone - 0.5) * 0.75;
        let eq: [f32; 2] = std::array::from_fn(|channel| {
            let sample = instruments[channel];
            approach(&mut self.low[channel], sample, self.crossover);
            let high = sample - self.low[channel];

            self.low[channel] * (1.0 - tilt) + high * (1.0 + tilt)
        });

        // A shared peak detector preserves the stereo image. Squash maps
        // threshold from 0.42 to 0.06 and compression ratio from 1:1 to 16:1.
        let peak = eq[0].abs().max(eq[1].abs());
        let threshold = 0.42 - p.squash * 0.36;
        let ratio = 1.0 + p.squash * 15.0;
        let target = if peak > threshold {
            (peak / threshold).powf(ratio.recip() - 1.0)
        } else {
            1.0
        };

        let speed = if target < self.gain {
            self.attack
        } else {
            self.release
        };
        approach(&mut self.gain, target, speed);
        let makeup = 1.0 + p.squash * 1.25;

        // Duck after compression so the compressor doesn't compensate for the kick.
        // Add drums with +6 dB makeup to preserve their attacks.
        std::array::from_fn(|channel| {
            let compressed = ceiling(eq[channel] * self.gain * makeup) * duck;

            ceiling(compressed + drums[channel] * 2.0)
        })
    }
}

fn ceiling(sample: f32) -> f32 {
    // Preserve peaks below 0.82 and gently saturate towards 0.98 above it.
    let excess = (sample.abs() - 0.82).max(0.0);

    sample.signum() * (sample.abs().min(0.82) + 0.16 * (excess / 0.16).tanh())
}
