use super::{BassParameters, distortion::DistortionParameters};

/// The continuous parameters affected by bass family transformations.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BassTimbre {
    pub morph: f32,
    pub warp: f32,
    pub sub: f32,
    pub filter: f32,
    pub resonance: f32,
    pub glide: f32,
    pub release: f32,
    pub drive: f32,
}

impl BassTimbre {
    pub fn new(parameters: BassParameters, distortion: DistortionParameters) -> Self {
        Self {
            morph: parameters.morph,
            warp: parameters.warp,
            sub: parameters.sub,
            filter: parameters.filter,
            resonance: parameters.resonance,
            glide: parameters.glide,
            release: parameters.release,
            drive: distortion.drive,
        }
    }

    pub(crate) fn interpolate(self, target: Self, amount: f32) -> Self {
        let blend = |from: f32, to: f32| from + (to - from) * amount;

        Self {
            morph: blend(self.morph, target.morph),
            warp: blend(self.warp, target.warp),
            sub: blend(self.sub, target.sub),
            filter: blend(self.filter, target.filter),
            resonance: blend(self.resonance, target.resonance),
            glide: blend(self.glide, target.glide),
            release: blend(self.release, target.release),
            drive: blend(self.drive, target.drive),
        }
    }
}
