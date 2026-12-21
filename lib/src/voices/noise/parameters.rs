use serde::Deserialize;

use crate::dsp::eq::EqParameters;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoiseTimbre {
    pub rate_a: f32,
    pub rate_b: f32,
    pub rate_c: f32,
    pub mix_a: f32,
    pub mix_b: f32,
    pub mix_c: f32,
    pub composite: f32,
    pub texture: f32,
    pub band_95: f32,
    pub band_210: f32,
    pub band_460: f32,
    pub band_1050: f32,
    pub band_2500: f32,
    pub band_5800: f32,
    pub harmonic_feedback: f32,
    pub drive: f32,
    pub drive_feedback: f32,
    pub low_tone: f32,
    pub high_tone: f32,
}

impl NoiseTimbre {
    pub(crate) fn continuous(self) -> [(&'static str, f32); 19] {
        [
            ("rate_a", self.rate_a),
            ("rate_b", self.rate_b),
            ("rate_c", self.rate_c),
            ("mix_a", self.mix_a),
            ("mix_b", self.mix_b),
            ("mix_c", self.mix_c),
            ("composite", self.composite),
            ("texture", self.texture),
            ("band_95", self.band_95),
            ("band_210", self.band_210),
            ("band_460", self.band_460),
            ("band_1050", self.band_1050),
            ("band_2500", self.band_2500),
            ("band_5800", self.band_5800),
            ("harmonic_feedback", self.harmonic_feedback),
            ("drive", self.drive),
            ("drive_feedback", self.drive_feedback),
            ("low_tone", self.low_tone),
            ("high_tone", self.high_tone),
        ]
    }

    pub(crate) fn interpolate(self, target: Self, amount: f32) -> Self {
        let lerp = |from: f32, to: f32| from + (to - from) * amount;

        Self {
            rate_a: lerp(self.rate_a, target.rate_a),
            rate_b: lerp(self.rate_b, target.rate_b),
            rate_c: lerp(self.rate_c, target.rate_c),
            mix_a: lerp(self.mix_a, target.mix_a),
            mix_b: lerp(self.mix_b, target.mix_b),
            mix_c: lerp(self.mix_c, target.mix_c),
            composite: lerp(self.composite, target.composite),
            texture: lerp(self.texture, target.texture),
            band_95: lerp(self.band_95, target.band_95),
            band_210: lerp(self.band_210, target.band_210),
            band_460: lerp(self.band_460, target.band_460),
            band_1050: lerp(self.band_1050, target.band_1050),
            band_2500: lerp(self.band_2500, target.band_2500),
            band_5800: lerp(self.band_5800, target.band_5800),
            harmonic_feedback: lerp(self.harmonic_feedback, target.harmonic_feedback),
            drive: lerp(self.drive, target.drive),
            drive_feedback: lerp(self.drive_feedback, target.drive_feedback),
            low_tone: lerp(self.low_tone, target.low_tone),
            high_tone: lerp(self.high_tone, target.high_tone),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoiseParameters {
    pub timbre: NoiseTimbre,
    pub eq: EqParameters,
    pub level: f32,
}
