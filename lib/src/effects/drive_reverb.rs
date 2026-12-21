use serde::Deserialize;

use crate::dsp::{delay::Delay, filter::OnePole, smoothing::approach};

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DriveReverbParameters {
    pub mix: f32,
    pub drive: f32,
    pub decay: f32,
}

impl DriveReverbParameters {
    pub(crate) fn continuous(self) -> [(&'static str, f32); 3] {
        [
            ("mix", self.mix),
            ("drive", self.drive),
            ("decay", self.decay),
        ]
    }
}

/// Saturation feeding a dense, mono diffusion tank.
pub struct DriveReverb {
    diffusion: [Delay; 3],
    tank: [Delay; 4],
    damped: [OnePole; 4],
    current: DriveReverbParameters,
    smoothing: f32,
    dc: OnePole,
    dc_speed: f32,
}

impl DriveReverb {
    pub fn new(sample_rate: u32, parameters: DriveReverbParameters) -> Self {
        let rate = sample_rate as f32;
        let delay = |seconds| Delay::new((rate * seconds) as usize);

        Self {
            diffusion: [0.0073, 0.0121, 0.0187].map(delay),
            tank: [0.0713, 0.0899, 0.1071, 0.1297].map(delay),
            damped: [OnePole::default(); 4],
            current: parameters,
            smoothing: (100.0 / rate).min(1.0),
            dc: OnePole::default(),
            dc_speed: (35.0 / rate).min(1.0),
        }
    }

    pub fn sample(&mut self, input: f32, target: DriveReverbParameters) -> f32 {
        approach(&mut self.current.mix, target.mix, self.smoothing);
        approach(&mut self.current.drive, target.drive, self.smoothing);
        approach(&mut self.current.decay, target.decay, self.smoothing);
        let p = self.current;

        // Saturation gain spans 1–33×, with square-root wet blending for subtle drive.
        let clipped = (input * (1.0 + p.drive * p.drive * 32.0)).tanh();
        let dry = input + (clipped - input) * p.drive.sqrt();
        let excitation = self
            .diffusion
            .iter_mut()
            .fold(dry, |value, line| line.diffuse(value));
        let taps = self.tank.each_ref().map(Delay::next);
        let reflection = taps.iter().sum::<f32>() * 0.5;

        // Reflect four unequal delay lines around their half-sum. Feedback remains below unity.
        let feedback = 0.67 + p.decay * 0.285;
        for (index, line) in self.tank.iter_mut().enumerate() {
            let damped = self.damped[index].process(taps[index] - reflection, 0.27);
            let polarity = if index.is_multiple_of(2) { 1.0 } else { -1.0 };
            line.push(excitation * polarity * 0.24 + damped * feedback);
        }

        let wet = (taps[0] - taps[1] + taps[2] - taps[3]) * 0.75;
        let mixed = dry * (1.0 - p.mix) + wet * p.mix;
        let dc = self.dc.process(mixed, self.dc_speed);

        mixed - dc
    }
}
