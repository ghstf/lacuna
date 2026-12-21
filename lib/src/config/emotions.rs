use serde::Deserialize;

use super::validation::normalized;

use crate::{
    music::{harmony::HarmonyParameters, riff::RiffParameters},
    voices::{
        bell::BellTimbre,
        pad::PadTimbre,
        strings::{DistortionTimbre, StringTimbre},
    },
};

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BassMood {
    pub morph: f32,
    pub warp: f32,
    pub sub: f32,
    pub filter: f32,
    pub motion: f32,
    pub glide: f32,
    pub release: f32,
    pub drive: f32,
    pub gain: f32,
    pub activity: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PercussionMood {
    pub density: f32,
    pub fracture: f32,
    pub evolve: f32,
    pub tone: f32,
    pub decay: f32,
    pub corrosion: f32,
    pub gain: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PadMood {
    pub parameters: PadTimbre,
    pub gain: f32,
    pub reverb_mix: f32,
    pub reverb_decay: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StringMood {
    pub timbre: StringTimbre,
    pub distortion: DistortionTimbre,
    pub reverb_mix: f32,
    pub reverb_decay: f32,
    pub riff: RiffParameters,
    pub gain: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoiseMood {
    pub drive: f32,
    pub texture: f32,
    pub composite: f32,
    pub harmonic_feedback: f32,
    pub drive_feedback: f32,
    pub high_tone: f32,
    pub reverb_mix: f32,
    pub reverb_decay: f32,
    pub gain: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BellMood {
    pub timbre: BellTimbre,
    pub activity: f32,
    pub gain: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mood {
    pub bass: BassMood,
    pub percussion: PercussionMood,
    pub pad: PadMood,
    pub strings: StringMood,
    pub noise: NoiseMood,
    pub bell: BellMood,
    pub harmony: HarmonyParameters,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmotionConfig {
    pub resume_bars: f32,
    pub follow_seconds: f32,
    pub grief: Mood,
    pub dread: Mood,
    pub panic: Mood,
    pub bloom: Mood,
    pub void: Mood,
    pub dream: Mood,
}

impl EmotionConfig {
    pub fn palette(self) -> [Mood; 6] {
        [
            self.grief, self.dread, self.panic, self.bloom, self.void, self.dream,
        ]
    }

    pub(crate) fn validate(self) -> Result<(), String> {
        for (name, duration) in [
            ("resume_bars", self.resume_bars),
            ("follow_seconds", self.follow_seconds),
        ] {
            if !duration.is_finite() || duration <= 0.0 {
                return Err(format!(
                    "emotions.{name}: expected a finite positive duration"
                ));
            }
        }

        let names = ["grief", "dread", "panic", "bloom", "void", "dream"];
        for (name, mood) in names.into_iter().zip(self.palette()) {
            let b = mood.bass;
            let p = mood.percussion;

            for (voice, values) in [
                (
                    "bass",
                    &[
                        ("morph", b.morph),
                        ("warp", b.warp),
                        ("sub", b.sub),
                        ("filter", b.filter),
                        ("motion", b.motion),
                        ("glide", b.glide),
                        ("release", b.release),
                        ("drive", b.drive),
                        ("gain", b.gain),
                        ("activity", b.activity),
                    ][..],
                ),
                (
                    "percussion",
                    &[
                        ("density", p.density),
                        ("fracture", p.fracture),
                        ("evolve", p.evolve),
                        ("tone", p.tone),
                        ("decay", p.decay),
                        ("corrosion", p.corrosion),
                        ("gain", p.gain),
                    ][..],
                ),
                ("harmony", &mood.harmony.continuous()[..]),
                ("bell.timbre", &mood.bell.timbre.continuous()[..]),
                (
                    "bell",
                    &[("activity", mood.bell.activity), ("gain", mood.bell.gain)][..],
                ),
                ("pad.parameters", &mood.pad.parameters.continuous()[..]),
                (
                    "pad",
                    &[
                        ("gain", mood.pad.gain),
                        ("reverb_mix", mood.pad.reverb_mix),
                        ("reverb_decay", mood.pad.reverb_decay),
                    ][..],
                ),
                (
                    "noise",
                    &[
                        ("drive", mood.noise.drive),
                        ("texture", mood.noise.texture),
                        ("composite", mood.noise.composite),
                        ("harmonic_feedback", mood.noise.harmonic_feedback),
                        ("drive_feedback", mood.noise.drive_feedback),
                        ("high_tone", mood.noise.high_tone),
                        ("reverb_mix", mood.noise.reverb_mix),
                        ("reverb_decay", mood.noise.reverb_decay),
                        ("gain", mood.noise.gain),
                    ][..],
                ),
                (
                    "strings",
                    &[
                        ("gain", mood.strings.gain),
                        ("reverb_mix", mood.strings.reverb_mix),
                        ("reverb_decay", mood.strings.reverb_decay),
                    ][..],
                ),
                ("strings.timbre", &mood.strings.timbre.continuous()[..]),
                (
                    "strings.distortion",
                    &mood.strings.distortion.continuous()[..],
                ),
                ("strings.riff", &mood.strings.riff.continuous()[..]),
            ] {
                normalized(&format!("emotions.{name}.{voice}"), values)?;
            }
        }

        Ok(())
    }
}
