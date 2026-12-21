use serde::Deserialize;

use crate::{
    effects::compressor::CompressorParameters,
    voices::{
        bass::{BassParameters, distortion::DistortionParameters},
        percussion::PercussionParameters,
    },
};

mod emotions;
mod families;

pub use emotions::{BassMood, EmotionConfig, Mood, PercussionMood};

pub use families::BassFamilies;
pub(crate) use families::{BassFamilyShape, FamilyRange};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    version: u32,
    pub music: MusicConfig,
    pub emotions: EmotionConfig,
    pub bass: BassConfig,
    pub percussion: PercussionParameters,
    pub master: CompressorParameters,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MusicConfig {
    pub tempo: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BassConfig {
    pub parameters: BassParameters,
    pub distortion: DistortionParameters,
    pub transition_bars: f32,
    pub families: BassFamilies,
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

        for (name, value) in definition.bass.parameters.continuous() {
            if !(0.0..=1.0).contains(&value) {
                return Err(format!(
                    "bass.parameters.{name}: expected a finite value between 0 and 1"
                ));
            }
        }

        for (name, value) in definition.bass.distortion.continuous() {
            if !(0.0..=1.0).contains(&value) {
                return Err(format!(
                    "bass.distortion.{name}: expected a finite value between 0 and 1"
                ));
            }
        }

        if !(40.0..=240.0).contains(&definition.music.tempo) {
            return Err("music.tempo: expected a finite tempo between 40 and 240 BPM".into());
        }

        for (name, value) in definition.percussion.continuous() {
            if !(0.0..=1.0).contains(&value) {
                return Err(format!(
                    "percussion.{name}: expected a finite value between 0 and 1"
                ));
            }
        }

        for (name, value) in [
            ("squash", definition.master.squash),
            ("tone", definition.master.tone),
            ("duck", definition.master.duck),
        ] {
            if !(0.0..=1.0).contains(&value) {
                return Err(format!(
                    "master.{name}: expected a finite value between 0 and 1"
                ));
            }
        }

        let duration = definition.bass.transition_bars;

        if !duration.is_finite() || duration <= 0.0 {
            return Err("bass.transition_bars: expected a finite positive duration".into());
        }

        definition.bass.families.validate()?;
        definition.emotions.validate()?;

        Ok(definition)
    }
}
