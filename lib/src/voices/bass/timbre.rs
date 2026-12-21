use super::{BassParameters, distortion::DistortionParameters};

/// The continuous parameters affected by bass family transformations.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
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
        self.combine(target, |from, to| from + (to - from) * amount)
    }

    pub(crate) fn difference(self, baseline: Self) -> Self {
        self.combine(baseline, |value, base| value - base)
    }

    pub(crate) fn offset(self, trim: Self) -> Self {
        self.combine(trim, |base, offset| (base + offset).clamp(0.0, 1.0))
    }

    fn combine(self, target: Self, blend: impl Fn(f32, f32) -> f32) -> Self {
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
