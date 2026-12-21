use serde::Deserialize;

use crate::{
    effects::{
        compressor::CompressorParameters, drive_reverb::DriveReverbParameters,
        reverb::ReverbParameters,
    },
    music::{
        harmony::{HarmonyParameters, Scale},
        riff::RiffParameters,
    },
    voices::{
        bass::{BassParameters, distortion::DistortionParameters},
        bell::BellTargets,
        noise::NoiseTargets,
        pad::PadParameters,
        percussion::PercussionParameters,
        strings::{
            DistortionParameters as StringDistortionParameters, StringParameters, StringTargets,
        },
    },
};

mod emotions;
mod families;
pub(crate) mod identity;
mod validation;

use validation::normalized;

pub use emotions::{
    BassMood, BellMood, EmotionConfig, Mood, NoiseMood, PadMood, PercussionMood, StringMood,
};

pub use families::BassFamilies;
pub(crate) use families::{BassFamilyShape, FamilyRange};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    version: u32,
    pub music: MusicConfig,
    pub emotions: EmotionConfig,
    pub identity: identity::IdentityFamilies,
    pub bass: BassConfig,
    pub percussion: PercussionParameters,
    pub pad: PadConfig,
    pub noise: NoiseTargets,
    pub bell: BellTargets,
    pub strings: StringConfig,
    pub master: CompressorParameters,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MusicConfig {
    pub tempo: f32,
    pub scales: Vec<Scale>,
    pub register: u8,
    pub harmony: HarmonyParameters,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BassConfig {
    pub parameters: BassParameters,
    pub distortion: DistortionParameters,
    pub transition_bars: f32,
    pub families: BassFamilies,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PadConfig {
    pub parameters: PadParameters,
    pub reverb: ReverbParameters,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StringConfig {
    pub parameters: StringParameters,
    pub distortion: StringDistortionParameters,
    pub drive_reverb: DriveReverbParameters,
    pub reverb: ReverbParameters,
    pub riff: RiffParameters,
}

impl StringConfig {
    pub fn targets(&self) -> StringTargets {
        StringTargets {
            parameters: self.parameters,
            distortion: self.distortion,
            drive_reverb: self.drive_reverb,
            reverb: self.reverb,
        }
    }
}

impl Config {
    pub fn parse(input: &str) -> Result<Self, String> {
        let definition: Self = toml::from_str(input).map_err(|error| error.to_string())?;

        if definition.version != 1 {
            return Err(format!(
                "version: unsupported version {}",
                definition.version
            ));
        }

        normalized("bass.parameters", &definition.bass.parameters.continuous())?;
        normalized("bass.distortion", &definition.bass.distortion.continuous())?;

        if !(40.0..=240.0).contains(&definition.music.tempo) {
            return Err("music.tempo: expected a finite tempo between 40 and 240 BPM".into());
        }

        normalized("percussion", &definition.percussion.continuous())?;
        normalized(
            "master",
            &[
                ("squash", definition.master.squash),
                ("tone", definition.master.tone),
                ("duck", definition.master.duck),
            ],
        )?;

        let duration = definition.bass.transition_bars;

        if !duration.is_finite() || duration <= 0.0 {
            return Err("bass.transition_bars: expected a finite positive duration".into());
        }

        if definition.music.scales.is_empty() {
            return Err("music.scales: expected at least one scale".into());
        }
        if definition.music.register > 3 {
            return Err("music.register: expected a register between 0 and 3".into());
        }
        normalized("music.harmony", &definition.music.harmony.continuous())?;
        normalized(
            "pad.parameters.timbre",
            &definition.pad.parameters.timbre.continuous(),
        )?;
        normalized(
            "pad.parameters",
            &[
                ("low_cut", definition.pad.parameters.low_cut),
                ("level", definition.pad.parameters.level),
            ],
        )?;

        normalized("pad.reverb", &definition.pad.reverb.continuous())?;

        let noise = &definition.noise;
        normalized(
            "noise.parameters.timbre",
            &noise.parameters.timbre.continuous(),
        )?;
        normalized("noise.parameters.eq", &noise.parameters.eq.continuous())?;
        normalized("noise.parameters", &[("level", noise.parameters.level)])?;
        normalized("noise.drive_reverb", &noise.drive_reverb.continuous())?;
        normalized("noise.reverb", &noise.reverb.continuous())?;

        let bell = &definition.bell;
        normalized(
            "bell.parameters.timbre",
            &bell.parameters.timbre.continuous(),
        )?;
        normalized("bell.parameters", &[("level", bell.parameters.level)])?;
        normalized("bell.reverb", &bell.reverb.continuous())?;

        let strings = &definition.strings;
        normalized(
            "strings.parameters.timbre",
            &strings.parameters.timbre.continuous(),
        )?;
        normalized(
            "strings.parameters",
            &[
                ("level", strings.parameters.level),
                ("strum", strings.parameters.strum),
            ],
        )?;
        normalized(
            "strings.distortion.timbre",
            &strings.distortion.timbre.continuous(),
        )?;
        normalized("strings.drive_reverb", &strings.drive_reverb.continuous())?;
        normalized("strings.reverb", &strings.reverb.continuous())?;
        normalized("strings.riff", &strings.riff.continuous())?;

        definition.bass.families.validate()?;
        definition.identity.validate()?;
        definition.emotions.validate()?;

        Ok(definition)
    }
}
