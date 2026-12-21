use serde::Deserialize;

use super::families::FamilyRange;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IdentityFamilies {
    pub(crate) percussion: [PercussionFamily; 4],
    pub(crate) pad: [PadFamily; 4],
    pub(crate) strings: [StringsFamily; 4],
    pub(crate) noise: [NoiseFamily; 4],
    pub(crate) bell: [BellFamily; 4],
}

impl IdentityFamilies {
    pub(super) fn validate(self) -> Result<(), String> {
        for (index, family) in self.percussion.into_iter().enumerate() {
            family.validate(&format!("identity.percussion.{index}"))?;
        }

        for (index, family) in self.pad.into_iter().enumerate() {
            family.validate(&format!("identity.pad.{index}"))?;
        }

        for (index, family) in self.strings.into_iter().enumerate() {
            family.validate(&format!("identity.strings.{index}"))?;
        }

        for (index, family) in self.noise.into_iter().enumerate() {
            family.validate(&format!("identity.noise.{index}"))?;
        }

        for (index, family) in self.bell.into_iter().enumerate() {
            family.validate(&format!("identity.bell.{index}"))?;
        }

        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PercussionFamily {
    pub(crate) tone: FamilyRange,
    pub(crate) decay: FamilyRange,
    pub(crate) corrosion: FamilyRange,
}

impl PercussionFamily {
    fn validate(self, path: &str) -> Result<(), String> {
        self.tone.validate(&format!("{path}.tone"))?;
        self.decay.validate(&format!("{path}.decay"))?;
        self.corrosion.validate(&format!("{path}.corrosion"))?;

        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PadFamily {
    pub(crate) bloom: FamilyRange,
    pub(crate) fade: FamilyRange,
    pub(crate) color: FamilyRange,
    pub(crate) glass: FamilyRange,
    pub(crate) shadow: FamilyRange,
    pub(crate) shimmer: FamilyRange,
    pub(crate) unison: FamilyRange,
    pub(crate) detune: FamilyRange,
    pub(crate) motion: FamilyRange,
    pub(crate) swarm: FamilyRange,
    pub(crate) reverb_mix: FamilyRange,
}

impl PadFamily {
    fn validate(self, path: &str) -> Result<(), String> {
        self.bloom.validate(&format!("{path}.bloom"))?;
        self.fade.validate(&format!("{path}.fade"))?;
        self.color.validate(&format!("{path}.color"))?;
        self.glass.validate(&format!("{path}.glass"))?;
        self.shadow.validate(&format!("{path}.shadow"))?;
        self.shimmer.validate(&format!("{path}.shimmer"))?;
        self.unison.validate(&format!("{path}.unison"))?;
        self.detune.validate(&format!("{path}.detune"))?;
        self.motion.validate(&format!("{path}.motion"))?;
        self.swarm.validate(&format!("{path}.swarm"))?;
        self.reverb_mix.validate(&format!("{path}.reverb_mix"))?;

        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StringsFamily {
    pub(crate) material: FamilyRange,
    pub(crate) tension: FamilyRange,
    pub(crate) attack: FamilyRange,
    pub(crate) decay: FamilyRange,
    pub(crate) body: FamilyRange,
    pub(crate) detune: FamilyRange,
    pub(crate) strum: FamilyRange,
    pub(crate) drive: FamilyRange,
    pub(crate) feedback: FamilyRange,
    pub(crate) reverb_mix: FamilyRange,
}

impl StringsFamily {
    fn validate(self, path: &str) -> Result<(), String> {
        self.material.validate(&format!("{path}.material"))?;
        self.tension.validate(&format!("{path}.tension"))?;
        self.attack.validate(&format!("{path}.attack"))?;
        self.decay.validate(&format!("{path}.decay"))?;
        self.body.validate(&format!("{path}.body"))?;
        self.detune.validate(&format!("{path}.detune"))?;
        self.strum.validate(&format!("{path}.strum"))?;
        self.drive.validate(&format!("{path}.drive"))?;
        self.feedback.validate(&format!("{path}.feedback"))?;
        self.reverb_mix.validate(&format!("{path}.reverb_mix"))?;

        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NoiseFamily {
    pub(crate) rate_a: FamilyRange,
    pub(crate) rate_b: FamilyRange,
    pub(crate) rate_c: FamilyRange,
    pub(crate) mix_a: FamilyRange,
    pub(crate) mix_b: FamilyRange,
    pub(crate) mix_c: FamilyRange,
    pub(crate) composite: FamilyRange,
    pub(crate) texture: FamilyRange,
    pub(crate) drive: FamilyRange,
    pub(crate) high_tone: FamilyRange,
    pub(crate) reverb_mix: FamilyRange,
}

impl NoiseFamily {
    fn validate(self, path: &str) -> Result<(), String> {
        self.rate_a.validate(&format!("{path}.rate_a"))?;
        self.rate_b.validate(&format!("{path}.rate_b"))?;
        self.rate_c.validate(&format!("{path}.rate_c"))?;
        self.mix_a.validate(&format!("{path}.mix_a"))?;
        self.mix_b.validate(&format!("{path}.mix_b"))?;
        self.mix_c.validate(&format!("{path}.mix_c"))?;
        self.composite.validate(&format!("{path}.composite"))?;
        self.texture.validate(&format!("{path}.texture"))?;
        self.drive.validate(&format!("{path}.drive"))?;
        self.high_tone.validate(&format!("{path}.high_tone"))?;
        self.reverb_mix.validate(&format!("{path}.reverb_mix"))?;

        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BellFamily {
    pub(crate) brightness: FamilyRange,
    pub(crate) hum: FamilyRange,
    pub(crate) decay: FamilyRange,
    pub(crate) reverb_mix: FamilyRange,
}

impl BellFamily {
    fn validate(self, path: &str) -> Result<(), String> {
        self.brightness.validate(&format!("{path}.brightness"))?;
        self.hum.validate(&format!("{path}.hum"))?;
        self.decay.validate(&format!("{path}.decay"))?;
        self.reverb_mix.validate(&format!("{path}.reverb_mix"))?;

        Ok(())
    }
}
