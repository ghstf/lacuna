use serde::Deserialize;

use crate::effects::{
    drive_reverb::{DriveReverb, DriveReverbParameters},
    reverb::{Reverb, ReverbParameters},
};

mod band;
mod carrier;
mod parameters;
mod synth;

pub use crate::dsp::eq::EqParameters;
pub use parameters::{NoiseParameters, NoiseTimbre};
use synth::Synth;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoiseTargets {
    pub parameters: NoiseParameters,
    pub drive_reverb: DriveReverbParameters,
    pub reverb: ReverbParameters,
}

pub struct Noise {
    synth: Synth,
    drive_reverb: DriveReverb,
    reverb: Reverb,
    targets: NoiseTargets,
}

impl Noise {
    pub fn new(sample_rate: u32, targets: NoiseTargets, seed: u64) -> Self {
        Self {
            synth: Synth::new(sample_rate, targets.parameters, seed),
            drive_reverb: DriveReverb::new(sample_rate, targets.drive_reverb),
            reverb: Reverb::new(sample_rate, targets.reverb),
            targets,
        }
    }

    pub fn set_targets(&mut self, targets: NoiseTargets) {
        self.synth.set_parameters(targets.parameters);
        self.targets = targets;
    }

    pub fn next_sample(&mut self, enabled: bool) -> [f32; 2] {
        let dry = if enabled { self.synth.sample() } else { 0.0 };
        let ambient = self.drive_reverb.sample(dry, self.targets.drive_reverb);

        self.reverb.sample([ambient; 2], self.targets.reverb)
    }
}
