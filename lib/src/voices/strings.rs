use serde::Deserialize;

use crate::{
    effects::{
        drive_reverb::{DriveReverb, DriveReverbParameters},
        reverb::{Reverb, ReverbParameters},
    },
    notes::NoteMessage,
};

mod body;
mod distortion;
mod parameters;
mod synth;
mod voice;

use distortion::Distortion;
pub use distortion::{DistortionParameters, DistortionTimbre};
pub use parameters::{StringParameters, StringTimbre};
use synth::Synth;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StringTargets {
    pub parameters: StringParameters,
    pub distortion: DistortionParameters,
    pub drive_reverb: DriveReverbParameters,
    pub reverb: ReverbParameters,
}

pub struct Strings {
    synth: Synth,
    distortion: Distortion,
    drive_reverb: DriveReverb,
    reverb: Reverb,
    targets: StringTargets,
}

impl Strings {
    pub fn new(sample_rate: u32, targets: StringTargets, seed: u64) -> Self {
        Self {
            synth: Synth::new(sample_rate, targets.parameters, seed),
            distortion: Distortion::new(sample_rate as f32, targets.distortion),
            drive_reverb: DriveReverb::new(sample_rate, targets.drive_reverb),
            reverb: Reverb::new(sample_rate, targets.reverb),
            targets,
        }
    }

    pub fn set_targets(&mut self, targets: StringTargets) {
        self.synth.set_parameters(targets.parameters);
        self.targets = targets;
    }

    pub fn note(&mut self, message: NoteMessage) {
        self.notes(&[message]);
    }

    pub fn notes(&mut self, messages: &[NoteMessage]) {
        self.synth.notes(messages);
    }

    pub fn next_sample(&mut self) -> [f32; 2] {
        let dry = self.synth.sample();
        let distorted = self.distortion.sample(dry, self.targets.distortion);
        let ambient = self
            .drive_reverb
            .sample(distorted, self.targets.drive_reverb);

        self.reverb.sample([ambient; 2], self.targets.reverb)
    }
}
