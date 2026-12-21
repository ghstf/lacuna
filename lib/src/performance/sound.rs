use rand::{RngExt, SeedableRng, rngs::SmallRng};

use crate::{
    config::{BassMood, BellMood, Config, Mood, NoiseMood, PadMood, PercussionMood, StringMood},
    dsp::smoothing::{approach, coefficient},
    effects::reverb::ReverbParameters,
    music::{
        harmony::{HarmonyIdentity, HarmonyParameters},
        riff::RiffParameters,
    },
    voices::{
        bass::timbre::BassTimbre, bell::BellTargets, noise::NoiseTargets, pad::PadParameters,
        percussion::PercussionParameters, strings::StringTargets,
    },
};

use super::field::{EmotionField, weights};

/// Post-voice gain targets, kept explicit as the ensemble grows.
#[derive(Clone, Copy, Debug)]
pub struct VoiceGains {
    pub bass: f32,
    pub percussion: f32,
    pub pad: f32,
    pub strings: f32,
    pub noise: f32,
    pub bell: f32,
}

impl VoiceGains {
    pub(crate) const UNITY: Self = Self {
        bass: 1.0,
        percussion: 1.0,
        pad: 1.0,
        strings: 1.0,
        noise: 1.0,
        bell: 1.0,
    };

    pub(crate) fn approach(&mut self, target: Self, coefficient: f32) {
        approach(&mut self.bass, target.bass, coefficient);
        approach(&mut self.percussion, target.percussion, coefficient);
        approach(&mut self.pad, target.pad, coefficient);
        approach(&mut self.strings, target.strings, coefficient);
        approach(&mut self.noise, target.noise, coefficient);
        approach(&mut self.bell, target.bell, coefficient);
    }
}

/// One coherent parameter snapshot for all voices and their mix gains.
#[derive(Clone, Copy)]
pub struct SoundTargets {
    pub identity: Option<HarmonyIdentity>,
    pub identity_revision: u32,
    pub bass: BassTimbre,
    pub bass_motion: f32,
    pub percussion: PercussionParameters,
    pub pad: PadParameters,
    pub pad_reverb: ReverbParameters,
    pub noise: NoiseTargets,
    pub bell: BellTargets,
    pub bell_activity: f32,
    pub strings: StringTargets,
    pub riff: RiffParameters,
    pub bass_activity: f32,
    pub harmony: HarmonyParameters,
    pub harmony_weights: [f32; 6],
    pub gains: VoiceGains,
}

impl SoundTargets {
    pub fn new(config: &Config) -> Self {
        Self {
            identity: None,
            identity_revision: 0,
            bass: BassTimbre::new(config.bass.parameters, config.bass.distortion),
            bass_motion: config.bass.parameters.motion,
            percussion: config.percussion,
            pad: config.pad.parameters,
            pad_reverb: config.pad.reverb,
            noise: config.noise,
            bell: config.bell,
            bell_activity: 0.0,
            strings: config.strings.targets(),
            riff: config.strings.riff,
            bass_activity: 0.0,
            harmony: config.music.harmony,
            harmony_weights: [1.0 / 6.0; 6],
            gains: VoiceGains::UNITY,
        }
    }
}

pub struct EmotionSound {
    defaults: SoundTargets,
    palette: [Mood; 6],
    current: [Mood; 6],
    target: [Mood; 6],
    selected: Option<usize>,
    random: SmallRng,
    strings_random: SmallRng,
    noise_random: SmallRng,
    bloom_phase: f32,
    gains: VoiceGains,
    harmony_weights: [f32; 6],
}

impl EmotionSound {
    pub fn new(config: &Config, seed: u32) -> Self {
        let palette = config.emotions.palette();
        let mut random = SmallRng::seed_from_u64(u64::from(seed));
        // Keep new string variations from shifting the other voices’ random stream.
        let mut strings_random = SmallRng::seed_from_u64(u64::from(seed) ^ 0x7374_7267);
        let mut noise_random = SmallRng::seed_from_u64(u64::from(seed) ^ 0x6e6f_6973);
        let current =
            palette.map(|mood| varied(mood, &mut random, &mut strings_random, &mut noise_random));
        let initial = blend(current, [1.0 / 6.0; 6]);

        Self {
            defaults: SoundTargets::new(config),
            palette,
            current,
            target: current,
            selected: None,
            random,
            strings_random,
            noise_random,
            bloom_phase: 0.0,
            gains: VoiceGains {
                bass: initial.bass.gain,
                percussion: initial.percussion.gain,
                pad: initial.pad.gain,
                strings: initial.strings.gain,
                noise: initial.noise.gain,
                bell: initial.bell.gain,
            },
            harmony_weights: [1.0 / 6.0; 6],
        }
    }

    pub fn arrive(&mut self, field: &EmotionField) {
        self.harmony_weights = weights(field.position());
        let mood = blend(self.current, self.harmony_weights);
        self.gains = VoiceGains {
            bass: mood.bass.gain,
            percussion: mood.percussion.gain,
            pad: mood.pad.gain,
            strings: mood.strings.gain,
            noise: mood.noise.gain,
            bell: mood.bell.gain,
        };
    }

    pub fn advance(&mut self, field: &EmotionField, bars: f32, seconds: f32) -> SoundTargets {
        let target_weights = weights(field.target());
        let dominant = target_weights
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0;

        // Hysteresis refreshes a mood on entry, then keeps its character stable.
        if field.target().length() < 0.45 || target_weights[dominant] < 0.55 {
            self.selected = None;
        } else if target_weights[dominant] > 0.70 && self.selected != Some(dominant) {
            self.target[dominant] = varied(
                self.palette[dominant],
                &mut self.random,
                &mut self.strings_random,
                &mut self.noise_random,
            );
            self.selected = Some(dominant);
        }

        let variation_amount = coefficient(seconds, 2.0);
        for (current, target) in self.current.iter_mut().zip(self.target) {
            *current = interpolate(*current, target, variation_amount);
        }

        let sounding = weights(field.position());
        let mood = blend(self.current, sounding);

        // Harmony follows the sounding position more slowly than timbre.
        let harmony_amount = coefficient(seconds, 12.0);

        for (weight, target) in self.harmony_weights.iter_mut().zip(sounding) {
            approach(weight, target, harmony_amount);
        }

        // A fully held Bloom breathes over 30 bars; other moods slow its phase.
        self.bloom_phase = (self.bloom_phase + bars * target_weights[3] / 30.0).rem_euclid(1.0);
        let swell = 0.5 - 0.5 * (std::f32::consts::TAU * self.bloom_phase).cos();
        let bloom = self.current[3];
        let gain_targets = VoiceGains {
            bass: mood.bass.gain - bloom.bass.gain * sounding[3] * 0.22 * (1.0 - swell),
            percussion: mood.percussion.gain
                - bloom.percussion.gain * sounding[3] * 0.40 * (1.0 - swell),
            pad: mood.pad.gain - bloom.pad.gain * sounding[3] * 0.30 * (1.0 - swell),
            strings: mood.strings.gain,
            noise: mood.noise.gain - bloom.noise.gain * sounding[3] * 0.08 * (1.0 - swell),
            bell: mood.bell.gain,
        };

        self.gains.approach(gain_targets, coefficient(seconds, 1.2));

        let b = mood.bass;
        let p = mood.percussion;
        let mut strings = self.defaults.strings;
        strings.parameters.timbre = mood.strings.timbre;
        strings.distortion.timbre = mood.strings.distortion;
        strings.reverb.mix = mood.strings.reverb_mix;
        strings.reverb.decay = mood.strings.reverb_decay;
        // Bloom lifts the resonant string body while maintaining its gain.
        strings.parameters.timbre.body =
            (strings.parameters.timbre.body + 0.06 * sounding[3] * swell).clamp(0.0, 1.0);

        let mut noise = self.defaults.noise;
        noise.parameters.timbre.drive = mood.noise.drive;
        noise.parameters.timbre.texture = mood.noise.texture;
        noise.parameters.timbre.composite = mood.noise.composite;
        noise.parameters.timbre.harmonic_feedback = mood.noise.harmonic_feedback;
        noise.parameters.timbre.drive_feedback = mood.noise.drive_feedback;
        noise.parameters.timbre.high_tone = mood.noise.high_tone;
        noise.reverb.mix = mood.noise.reverb_mix;
        noise.reverb.decay = mood.noise.reverb_decay;

        let mut bell = self.defaults.bell;
        bell.parameters.timbre = mood.bell.timbre;

        SoundTargets {
            identity: None,
            identity_revision: 0,
            bass: BassTimbre {
                morph: b.morph,
                warp: b.warp,
                sub: b.sub,
                filter: b.filter,
                resonance: self.defaults.bass.resonance,
                glide: b.glide,
                release: b.release,
                drive: b.drive,
            },
            bass_motion: b.motion,
            percussion: PercussionParameters {
                density: p.density,
                fracture: p.fracture,
                evolve: p.evolve,
                tone: p.tone,
                decay: p.decay,
                corrosion: p.corrosion,
                level: self.defaults.percussion.level,
            },
            pad: PadParameters {
                timbre: mood.pad.parameters,
                ..self.defaults.pad
            },
            pad_reverb: ReverbParameters {
                mix: mood.pad.reverb_mix,
                decay: mood.pad.reverb_decay,
                ..self.defaults.pad_reverb
            },
            noise,
            bell,
            bell_activity: mood.bell.activity,
            strings,
            riff: mood.strings.riff,
            bass_activity: b.activity,
            harmony: mood.harmony,
            harmony_weights: self.harmony_weights,
            gains: self.gains,
        }
    }
}

fn blend(palette: [Mood; 6], weights: [f32; 6]) -> Mood {
    let mut mix = palette[0];
    let mut total = weights[0];

    for (mood, weight) in palette.into_iter().zip(weights).skip(1) {
        total += weight;
        if total > 0.0 {
            mix = interpolate(mix, mood, weight / total);
        }
    }

    mix
}

fn interpolate(a: Mood, b: Mood, amount: f32) -> Mood {
    let lerp = |from: f32, to: f32| from + (to - from) * amount;

    Mood {
        bass: BassMood {
            morph: lerp(a.bass.morph, b.bass.morph),
            warp: lerp(a.bass.warp, b.bass.warp),
            sub: lerp(a.bass.sub, b.bass.sub),
            filter: lerp(a.bass.filter, b.bass.filter),
            motion: lerp(a.bass.motion, b.bass.motion),
            glide: lerp(a.bass.glide, b.bass.glide),
            release: lerp(a.bass.release, b.bass.release),
            drive: lerp(a.bass.drive, b.bass.drive),
            gain: lerp(a.bass.gain, b.bass.gain),
            activity: lerp(a.bass.activity, b.bass.activity),
        },
        pad: PadMood {
            parameters: a.pad.parameters.interpolate(b.pad.parameters, amount),
            gain: lerp(a.pad.gain, b.pad.gain),
            reverb_mix: lerp(a.pad.reverb_mix, b.pad.reverb_mix),
            reverb_decay: lerp(a.pad.reverb_decay, b.pad.reverb_decay),
        },
        harmony: a.harmony.interpolate(b.harmony, amount),
        bell: BellMood {
            timbre: a.bell.timbre.interpolate(b.bell.timbre, amount),
            activity: lerp(a.bell.activity, b.bell.activity),
            gain: lerp(a.bell.gain, b.bell.gain),
        },
        noise: NoiseMood {
            drive: lerp(a.noise.drive, b.noise.drive),
            texture: lerp(a.noise.texture, b.noise.texture),
            composite: lerp(a.noise.composite, b.noise.composite),
            harmonic_feedback: lerp(a.noise.harmonic_feedback, b.noise.harmonic_feedback),
            drive_feedback: lerp(a.noise.drive_feedback, b.noise.drive_feedback),
            high_tone: lerp(a.noise.high_tone, b.noise.high_tone),
            reverb_mix: lerp(a.noise.reverb_mix, b.noise.reverb_mix),
            reverb_decay: lerp(a.noise.reverb_decay, b.noise.reverb_decay),
            gain: lerp(a.noise.gain, b.noise.gain),
        },
        strings: StringMood {
            timbre: a.strings.timbre.interpolate(b.strings.timbre, amount),
            distortion: a
                .strings
                .distortion
                .interpolate(b.strings.distortion, amount),
            reverb_mix: lerp(a.strings.reverb_mix, b.strings.reverb_mix),
            reverb_decay: lerp(a.strings.reverb_decay, b.strings.reverb_decay),
            riff: a.strings.riff.interpolate(b.strings.riff, amount),
            gain: lerp(a.strings.gain, b.strings.gain),
        },
        percussion: PercussionMood {
            density: lerp(a.percussion.density, b.percussion.density),
            fracture: lerp(a.percussion.fracture, b.percussion.fracture),
            evolve: lerp(a.percussion.evolve, b.percussion.evolve),
            tone: lerp(a.percussion.tone, b.percussion.tone),
            decay: lerp(a.percussion.decay, b.percussion.decay),
            corrosion: lerp(a.percussion.corrosion, b.percussion.corrosion),
            gain: lerp(a.percussion.gain, b.percussion.gain),
        },
    }
}

fn varied(
    mut mood: Mood,
    random: &mut SmallRng,
    strings_random: &mut SmallRng,
    noise_random: &mut SmallRng,
) -> Mood {
    let [energy, color, space, motion] = std::array::from_fn(|_| random.random_range(-1.0..1.0));
    let mut vary = |value, axis, span| vary_value(value, axis, span, random);

    let b = &mut mood.bass;
    b.morph = vary(b.morph, color, None);
    b.warp = vary(b.warp, energy, None);
    b.sub = vary(b.sub, -energy, None);
    b.filter = vary(b.filter, motion, None);
    b.motion = vary(b.motion, motion, None);
    b.glide = vary(b.glide, motion, None);
    b.release = vary(b.release, space, None);
    b.drive = vary(b.drive, energy, None);
    b.activity = vary(b.activity, energy, None);

    let p = &mut mood.percussion;
    p.density = vary(p.density, energy, Some(0.04));
    p.fracture = vary(p.fracture, energy, Some(0.035));
    p.evolve = vary(p.evolve, motion, None);
    p.tone = vary(p.tone, color, Some(0.035));
    p.decay = vary(p.decay, space, None);
    p.corrosion = vary(p.corrosion, motion, None);

    let pad = &mut mood.pad.parameters;
    pad.bloom = vary(pad.bloom, space, None);
    pad.fade = vary(pad.fade, space, None);
    pad.color = vary(pad.color, color, None);
    pad.glass = vary(pad.glass, color, None);
    pad.shadow = vary(pad.shadow, motion, None);
    pad.shimmer = vary(pad.shimmer, color, None);
    pad.drift = vary(pad.drift, motion, None);
    pad.detune = vary(pad.detune, motion, None);
    pad.clash = vary(pad.clash, motion, None);
    pad.space = vary(pad.space, space, None);
    pad.depth = vary(pad.depth, space, None);

    // Mix variation is relative, so a silent region stays silent.
    b.gain = (b.gain * random.random_range(0.9..1.1)).clamp(0.0, 1.0);
    p.gain = (p.gain * random.random_range(0.9..1.1)).clamp(0.0, 1.0);
    mood.pad.gain = (mood.pad.gain * random.random_range(0.9..1.1)).clamp(0.0, 1.0);
    // Share the visit axes, with an independent stream for the string parameters.
    let mut vary_string = |value, axis, span| vary_value(value, axis, span, strings_random);
    let strings = &mut mood.strings;
    strings.timbre.material = vary_string(strings.timbre.material, motion, None);
    strings.timbre.tension = vary_string(strings.timbre.tension, motion, None);
    strings.timbre.decay = vary_string(strings.timbre.decay, space, None);
    strings.timbre.attack = vary_string(strings.timbre.attack, energy, None);
    strings.timbre.body = vary_string(strings.timbre.body, motion, None);
    strings.timbre.detune = vary_string(strings.timbre.detune, motion, None);
    strings.distortion.drive = vary_string(strings.distortion.drive, energy, None);
    strings.distortion.feedback = vary_string(strings.distortion.feedback, motion, None);
    strings.distortion.tone = vary_string(strings.distortion.tone, color, None);
    strings.reverb_mix = vary_string(strings.reverb_mix, space, None);
    strings.reverb_decay = vary_string(strings.reverb_decay, space, None);
    strings.riff.density = vary_string(strings.riff.density, energy, Some(0.06));
    strings.riff.fracture = vary_string(strings.riff.fracture, energy, Some(0.05));
    strings.riff.ghosts = vary_string(strings.riff.ghosts, motion, None);
    strings.riff.evolve = vary_string(strings.riff.evolve, motion, None);
    strings.riff.gate = vary_string(strings.riff.gate, -energy, None);
    strings.riff.motion = vary_string(strings.riff.motion, motion, None);

    strings.gain = (strings.gain * strings_random.random_range(0.9..1.1)).clamp(0.0, 1.0);

    // Preserve existing random sequences while varying the added noise bed.
    let mut vary_noise = |value, axis, span| vary_value(value, axis, span, noise_random);
    let noise = &mut mood.noise;
    noise.drive = vary_noise(noise.drive, energy, None);
    noise.texture = vary_noise(noise.texture, color, None);
    noise.composite = vary_noise(noise.composite, energy, None);
    noise.harmonic_feedback = vary_noise(noise.harmonic_feedback, motion, None);
    noise.drive_feedback = vary_noise(noise.drive_feedback, motion, None);
    noise.high_tone = vary_noise(noise.high_tone, color, None);
    noise.reverb_mix = vary_noise(noise.reverb_mix, space, None);
    noise.reverb_decay = vary_noise(noise.reverb_decay, space, None);
    noise.gain = (noise.gain * noise_random.random_range(0.9..1.1)).clamp(0.0, 1.0);

    mood
}

fn vary_value(value: f32, axis: f32, span: Option<f32>, random: &mut SmallRng) -> f32 {
    // Center values can vary by up to 0.20; values at the extremes by 0.04.
    let span = span.unwrap_or(0.04 + 0.16 * 4.0 * value * (1.0 - value));
    let offset = (axis * 0.8 + random.random_range(-1.0..1.0) * 0.2) * span;

    (value + offset).clamp(0.0, 1.0)
}
