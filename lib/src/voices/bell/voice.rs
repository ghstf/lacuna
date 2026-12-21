use std::f32::consts::TAU;

use crate::dsp::{
    pitch::midi_to_hz,
    smoothing::{approach, sample_coefficient},
};

use super::BellTimbre;

#[derive(Clone, Copy, Default)]
struct Partial {
    sine: f32,
    cosine: f32,
    step_sine: f32,
    step_cosine: f32,
    amplitude: f32,
    decay: f32,
}

impl Partial {
    fn new(rate: f32, frequency: f32, amplitude: f32, decay_seconds: f32) -> Self {
        // Omit partials near Nyquist, where they would otherwise alias into the audible band.
        if frequency >= rate * 0.45 {
            return Self::default();
        }

        let (step_sine, step_cosine) = (TAU * frequency / rate).sin_cos();

        Self {
            sine: 0.0,
            cosine: 1.0,
            step_sine,
            step_cosine,
            amplitude,
            decay: 1.0 - sample_coefficient(rate, decay_seconds),
        }
    }

    fn sample(&mut self) -> f32 {
        let sample = self.sine * self.amplitude;

        // Rotate a unit oscillator by its fixed phase increment without per-sample trigonometry.
        let sine = self.sine * self.step_cosine + self.cosine * self.step_sine;
        self.cosine = self.cosine * self.step_cosine - self.sine * self.step_sine;
        self.sine = sine;
        self.amplitude *= self.decay;

        sample
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Voice {
    active: bool,
    strike: [Partial; 4],
    hum: Partial,
    onset: f32,
    onset_rate: f32,
    hum_onset: f32,
    hum_rate: f32,
    pan: [f32; 2],
    last: [f32; 2],
}

impl Voice {
    pub(super) fn new(rate: f32, note: u8, velocity: f32, pan: f32, timbre: BellTimbre) -> Self {
        let frequency = midi_to_hz(f32::from(note));
        let brightness = timbre.brightness;
        let sustain = 0.5 + 2.5 * timbre.decay.powi(2);

        // The upper inharmonic modes die quickly, leaving the pitched fundamental and hum.
        let modes = [
            (1.0, 0.46, sustain),
            (2.0, 0.18 * brightness, sustain * 0.54),
            (2.76, 0.24 * brightness, sustain * 0.24),
            (5.40, 0.10 * brightness, sustain * 0.10),
        ];

        Self {
            active: true,
            strike: modes.map(|(ratio, amplitude, decay)| {
                Partial::new(rate, frequency * ratio, amplitude * velocity, decay)
            }),
            // A slightly detuned fundamental creates a slow beating, voice-like resonance.
            hum: Partial::new(
                rate,
                frequency * 1.002,
                0.42 * timbre.hum * velocity,
                1.0 + 3.5 * timbre.decay.powi(2),
            ),
            onset: 0.0,
            onset_rate: sample_coefficient(rate, 0.006),
            hum_onset: 0.0,
            hum_rate: sample_coefficient(rate, 0.15),
            pan: [(0.5 - pan * 0.5).sqrt(), (0.5 + pan * 0.5).sqrt()],
            last: [0.0; 2],
        }
    }

    pub(super) fn energy(&self) -> f32 {
        if !self.active {
            return 0.0;
        }

        self.hum.amplitude
            + self
                .strike
                .iter()
                .map(|partial| partial.amplitude)
                .sum::<f32>()
    }

    pub(super) fn last(&self) -> [f32; 2] {
        self.last
    }

    pub(super) fn sample(&mut self) -> [f32; 2] {
        if !self.active || self.energy() < 0.00001 {
            self.active = false;
            self.last = [0.0; 2];

            return self.last;
        }

        approach(&mut self.onset, 1.0, self.onset_rate);
        approach(&mut self.hum_onset, 1.0, self.hum_rate);
        let strike = self.strike.iter_mut().map(Partial::sample).sum::<f32>();
        let sample = strike * self.onset + self.hum.sample() * self.hum_onset;
        self.last = self.pan.map(|gain| gain * sample);

        self.last
    }
}
