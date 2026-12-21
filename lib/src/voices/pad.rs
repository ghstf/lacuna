use std::f32::consts::TAU;

use rand::{RngExt, SeedableRng, rngs::SmallRng};

use crate::{
    dsp::{
        delay::Delay,
        filter::{OnePole, low_pass_coefficient},
        smoothing::sample_coefficient,
    },
    notes::NoteMessage,
};

mod parameters;
mod reverb;
mod voices;

pub use parameters::{PadParameters, PadTimbre};
use reverb::Reverb;
use voices::Voices;

pub struct Pad {
    rate: f32,
    voices: Voices,
    reverb: Reverb,
    current: PadParameters,
    target: PadParameters,
    smoothing: f32,
    phase: f32,
    noise: SmallRng,
    breath: OnePole,
    air: OnePole,
    breath_alpha: f32,
    air_alpha: f32,
    chorus: [Delay; 2],
    low: [OnePole; 2],
    low_cut: [OnePole; 2],
}

impl Pad {
    pub fn new(sample_rate: u32, parameters: PadParameters, seed: u64) -> Self {
        let rate = sample_rate as f32;

        Self {
            rate,
            voices: Voices::new(rate, parameters.timbre),
            reverb: Reverb::new(rate),
            current: parameters,
            target: parameters,
            // Smooth timbre changes over 12 ms.
            smoothing: sample_coefficient(rate, 0.012),
            phase: 0.0,
            noise: SmallRng::seed_from_u64(seed),
            breath: OnePole::default(),
            air: OnePole::default(),
            // Band-shaped breath occupies roughly 300–4500 Hz.
            breath_alpha: low_pass_coefficient(rate, 300.0),
            air_alpha: low_pass_coefficient(rate, 4500.0),
            // Reserve 35 ms per channel for the modulated halo.
            chorus: std::array::from_fn(|_| Delay::new((rate * 0.035).ceil() as usize + 2)),
            low: [OnePole::default(); 2],
            low_cut: [OnePole::default(); 2],
        }
    }

    pub fn note(&mut self, message: NoteMessage) {
        self.voices.note(message);
    }

    pub fn set_parameters(&mut self, parameters: PadParameters) {
        if self.target.timbre.bloom != parameters.timbre.bloom
            || self.target.timbre.fade != parameters.timbre.fade
        {
            self.voices
                .configure(parameters.timbre.bloom, parameters.timbre.fade);
        }

        self.target = parameters;
    }

    pub fn next_sample(&mut self) -> [f32; 2] {
        self.current = self.current.interpolate(self.target, self.smoothing);

        let p = self.current.timbre;

        // Global motion sweeps from 0.015 to 0.515 Hz.
        self.phase = (self.phase + (0.015 + p.motion * p.motion * 0.5) / self.rate).fract();
        let (mut dry, activity) = self.voices.sample(&p, self.phase, 1.0);

        let noise = self.noise.random_range(-1.0..1.0);
        let breath = self.breath.process(noise, self.breath_alpha);
        let air = self.air.process(noise, self.air_alpha);
        let air = (air - breath) * p.breath * 0.05 * activity;

        // Shadow darkens the upper harmonics; erosion adds soft saturation.
        let cutoff = 240.0 + p.color * p.color * 12_000.0 / (1.0 + p.shadow * 3.0);
        let alpha = low_pass_coefficient(self.rate, cutoff.min(self.rate * 0.3));

        for (channel, sample) in dry.iter_mut().enumerate() {
            let clean = self.low[channel].process(*sample + air, alpha);
            *sample = clean
                + ((clean * (1.0 + p.erosion * 4.0)).tanh() / (1.0 + p.erosion * 1.8) - clean)
                    * p.erosion;
        }

        // A short modulated stereo halo adds movement while preserving the mono core.
        let delayed: [f32; 2] = std::array::from_fn(|channel| {
            let movement = (self.phase * TAU * 1.7 + channel as f32 * 1.9).sin();
            let seconds = [0.019, 0.027][channel] + movement * (0.0006 + p.drift * 0.0018);
            let value = self.chorus[channel].tap(seconds * self.rate);
            self.chorus[channel].push(dry[channel]);

            value
        });

        let side = (delayed[0] - delayed[1]) * (p.unison * 0.25 + p.space * 0.12);
        dry[0] += side;
        dry[1] -= side;

        let wet = self
            .reverb
            .sample(dry, p.depth, p.shadow, (self.phase * TAU).sin());
        let combined: [f32; 2] = std::array::from_fn(|channel| {
            dry[channel] * (1.0 - p.space * 0.45) + wet[channel] * p.space * 0.85
        });

        let mid = (combined[0] + combined[1]) * 0.5;

        // Smooth high-pass estimate with a 20–700 Hz cutoff, bypassed at zero.
        let cut = 20.0 * 35.0_f32.powf(self.current.low_cut);
        let cut_alpha = low_pass_coefficient(self.rate, cut.min(self.rate * 0.3));

        std::array::from_fn(|channel| {
            let widened = mid + (combined[channel] - mid) * p.width;
            let low = self.low_cut[channel].process(widened, cut_alpha);
            let shaped = widened - low * (self.current.low_cut * 100.0).min(1.0);
            let magnitude = shaped.abs();

            // Soft ceiling retains small signals, approaching 0.88 at high amplitude.
            let limited = if magnitude <= 0.5 {
                shaped * 0.88
            } else {
                shaped.signum() * (0.44 + 0.44 * ((magnitude - 0.5) * 2.0).tanh())
            };

            limited * self.current.level
        })
    }
}
