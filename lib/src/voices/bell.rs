use serde::Deserialize;

use crate::{
    dsp::smoothing::sample_coefficient,
    effects::reverb::{Reverb, ReverbParameters},
};

mod voice;

use voice::Voice;

const VOICES: usize = 8;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BellTimbre {
    pub brightness: f32,
    pub hum: f32,
    pub decay: f32,
}

impl BellTimbre {
    pub(crate) fn continuous(self) -> [(&'static str, f32); 3] {
        [
            ("brightness", self.brightness),
            ("hum", self.hum),
            ("decay", self.decay),
        ]
    }

    pub(crate) fn interpolate(self, target: Self, amount: f32) -> Self {
        let lerp = |from: f32, to: f32| from + (to - from) * amount;

        Self {
            brightness: lerp(self.brightness, target.brightness),
            hum: lerp(self.hum, target.hum),
            decay: lerp(self.decay, target.decay),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BellParameters {
    pub timbre: BellTimbre,
    pub level: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BellTargets {
    pub parameters: BellParameters,
    pub reverb: ReverbParameters,
}

/// A polyphonic struck resonator. Each note rings independently into a shared stereo space.
pub struct Bell {
    voices: [Voice; VOICES],
    reverb: Reverb,
    targets: BellTargets,
    rate: f32,
    residual: [f32; 2],
    residual_decay: f32,
    next_pan: usize,
}

impl Bell {
    pub fn new(sample_rate: u32, targets: BellTargets) -> Self {
        let rate = sample_rate as f32;

        Self {
            voices: [Voice::default(); VOICES],
            reverb: Reverb::new(sample_rate, targets.reverb),
            targets,
            rate,
            residual: [0.0; 2],
            residual_decay: 1.0 - sample_coefficient(rate, 0.002),
            next_pan: 0,
        }
    }

    pub fn set_targets(&mut self, targets: BellTargets) {
        self.targets = targets;
    }

    pub fn strike(&mut self, note: u8, velocity: f32) {
        if !velocity.is_finite() || velocity <= 0.0 {
            return;
        }

        // Reuse the quietest resonator, preserving its final sample during a short fade.
        let voice = self
            .voices
            .iter_mut()
            .min_by(|a, b| a.energy().total_cmp(&b.energy()))
            .expect("the bell has a fixed nonempty voice pool");
        for (residual, last) in self.residual.iter_mut().zip(voice.last()) {
            *residual += last;
        }

        let pan = [-0.35, 0.24, -0.12, 0.35, -0.24, 0.12][self.next_pan];
        self.next_pan = (self.next_pan + 1) % 6;
        *voice = Voice::new(
            self.rate,
            note,
            velocity.min(1.0),
            pan,
            self.targets.parameters.timbre,
        );
    }

    pub fn next_sample(&mut self) -> [f32; 2] {
        let mut dry = self.residual;
        for sample in &mut self.residual {
            *sample *= self.residual_decay;
        }

        for voice in &mut self.voices {
            let frame = voice.sample();
            dry[0] += frame[0];
            dry[1] += frame[1];
        }

        self.reverb.sample(
            dry.map(|sample| sample * self.targets.parameters.level),
            self.targets.reverb,
        )
    }
}
