use serde::Deserialize;

use crate::voices::bass::{BassParameters, distortion::DistortionParameters};

mod families;

pub use families::BassFamilies;
pub(crate) use families::{BassFamilyShape, FamilyRange};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    version: u32,
    pub bass: BassConfig,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BassConfig {
    pub parameters: BassParameters,
    pub distortion: DistortionParameters,
    pub transition_seconds: f32,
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

        let duration = definition.bass.transition_seconds;

        if !duration.is_finite() || duration <= 0.0 {
            return Err("bass.transition_seconds: expected a finite positive duration".into());
        }

        definition.bass.families.validate()?;

        Ok(definition)
    }
}
