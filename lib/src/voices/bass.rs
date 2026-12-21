use std::f32::consts::{PI, TAU};

use serde::Deserialize;

use crate::{
    dsp::{
        pitch::midi_to_hz,
        smoothing::{approach, sample_coefficient},
    },
    notes::{HeldNote, HeldNotes, NoteMessage},
};

pub mod distortion;
pub mod timbre;

use distortion::{Distortion, DistortionParameters};
use timbre::BassTimbre;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Octave {
    Down,
    Normal,
    Up,
}

impl Octave {
    fn semitones(self) -> f32 {
        match self {
            Self::Down => -12.0,
            Self::Normal => 0.0,
            Self::Up => 12.0,
        }
    }
}

/// Continuous sound-design controls are normalized to 0–1.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BassParameters {
    pub morph: f32,
    pub warp: f32,
    pub sub: f32,
    pub filter: f32,
    pub resonance: f32,
    pub motion: f32,
    pub glide: f32,
    pub release: f32,
    pub octave: Octave,
    pub level: f32,
}

impl Default for BassParameters {
    fn default() -> Self {
        Self {
            morph: 0.35,
            warp: 0.2,
            sub: 0.55,
            filter: 0.4,
            resonance: 0.2,
            motion: 0.15,
            glide: 0.15,
            release: 0.3,
            octave: Octave::Normal,
            level: 0.65,
        }
    }
}

impl BassParameters {
    pub(crate) fn continuous(&self) -> [(&'static str, f32); 9] {
        [
            ("morph", self.morph),
            ("warp", self.warp),
            ("sub", self.sub),
            ("filter", self.filter),
            ("resonance", self.resonance),
            ("motion", self.motion),
            ("glide", self.glide),
            ("release", self.release),
            ("level", self.level),
        ]
    }
}

pub struct Bass {
    rate: f32,
    parameters: BassParameters,
    target: BassTimbre,
    target_motion: f32,
    distortion: Distortion,
    held: HeldNotes,
    selected: Option<HeldNote>,
    phase: f32,
    sub_phase: f32,
    motion_phase: f32,
    hz: f32,
    target_hz: f32,
    envelope: f32,
    low_1: f32,
    low_2: f32,
    dc: f32,
}

impl Bass {
    pub fn new(
        sample_rate: u32,
        parameters: BassParameters,
        distortion: DistortionParameters,
    ) -> Self {
        assert!(sample_rate >= 1000, "invalid audio sample rate");

        // Start the idle oscillators at F♯1 (MIDI 30), before any note is held.
        Self {
            rate: sample_rate as f32,
            parameters,
            target: BassTimbre::new(parameters, distortion),
            target_motion: parameters.motion,
            distortion: Distortion::new(sample_rate, distortion),
            held: HeldNotes::default(),
            selected: None,
            phase: 0.0,
            sub_phase: 0.0,
            motion_phase: 0.0,
            hz: 46.2493,
            target_hz: 46.2493,
            envelope: 0.0,
            low_1: 0.0,
            low_2: 0.0,
            dc: 0.0,
        }
    }

    /// Release by identity, allowing independent notes of the same pitch.
    pub fn note(&mut self, message: NoteMessage) {
        self.held.apply(message);
        self.selected = self.held.lowest();

        if let Some(note) = self.selected {
            // Keep the main oscillator at least 18 Hz and well below Nyquist.
            let pitch = f32::from(note.note) + self.parameters.octave.semitones();
            self.target_hz = midi_to_hz(pitch).clamp(18.0, self.rate * 0.08);
        }
    }

    pub fn set_timbre(&mut self, timbre: BassTimbre) {
        self.target = timbre;
        self.distortion.set_drive(timbre.drive);
    }

    pub fn set_motion(&mut self, motion: f32) {
        self.target_motion = motion;
    }

    fn smooth_timbre(&mut self) {
        // Per-sample control smoothing avoids abrupt changes at block boundaries
        // and has an approximately 10 ms response at 48 kHz.
        let step = |current: &mut f32, target: f32| approach(current, target, 0.002);

        step(&mut self.parameters.morph, self.target.morph);
        step(&mut self.parameters.warp, self.target.warp);
        step(&mut self.parameters.sub, self.target.sub);
        step(&mut self.parameters.filter, self.target.filter);
        step(&mut self.parameters.resonance, self.target.resonance);
        step(&mut self.parameters.glide, self.target.glide);
        step(&mut self.parameters.release, self.target.release);
        step(&mut self.parameters.motion, self.target_motion);
    }

    pub fn next_sample(&mut self) -> f32 {
        self.smooth_timbre();

        let p = self.parameters;
        let velocity = self.selected.map_or(0.0, |note| note.velocity);

        // Approach note velocity with an 8 ms attack time constant. The squared
        // release control spans 30 ms to 4.03 s for finer short-tail adjustment.
        let envelope_seconds = if self.selected.is_some() {
            0.008
        } else {
            0.03 + p.release * p.release * 4.0
        };

        // A one-pole exponential coefficient makes these time constants rate-independent.
        approach(
            &mut self.envelope,
            velocity,
            sample_coefficient(self.rate, envelope_seconds),
        );

        if self.selected.is_some() {
            // Pitch follows the same exponential rule, with a 1–351 ms glide.
            let glide_seconds = 0.001 + p.glide * p.glide * 0.35;
            approach(
                &mut self.hz,
                self.target_hz,
                sample_coefficient(self.rate, glide_seconds),
            );
        }

        // The slow LFO runs at 0.07–1.27 Hz and shifts the morph by at most
        // 15% of its full range. Both effects grow with the motion control.
        self.motion_phase = (self.motion_phase + (0.07 + p.motion * 1.2) / self.rate).fract();
        let motion = (self.motion_phase * TAU).sin();
        let morph = (p.morph + motion * p.motion * 0.15).clamp(0.0, 1.0);

        // Phase is measured in cycles; the clean sine sub tracks one octave below.
        let step = self.hz / self.rate;
        self.phase = (self.phase + step).fract();
        self.sub_phase = (self.sub_phase + step * 0.5).fract();

        // Warp adds a phase-modulated second harmonic, up to 22% of the main wave.
        let harmonic = (self.phase * TAU * 2.0 + (self.phase * TAU).sin() * p.warp * 2.0).sin();
        let main = waveform(self.phase, step, morph, p.warp) + harmonic * p.warp * 0.22;

        // Preserve the reference's balance: adding sub reduces the main wave by
        // up to 35%, introduces up to 70% sine, and leaves headroom before filtering.
        let input =
            (main * (1.0 - p.sub * 0.35) + (self.sub_phase * TAU).sin() * p.sub * 0.7) * 0.48;

        // Map filter exponentially from 45 Hz to 6 kHz (ln(6000 / 45) ≈ 4.893).
        // Motion shifts the log cutoff; the upper limit keeps it below Nyquist.
        let cutoff = (45.0 * (p.filter * 4.892852 + motion * p.motion * 0.5).exp())
            .clamp(25.0, self.rate * 0.2);

        // State-variable low-pass: prewarp the cutoff for trapezoidal integration.
        // Higher resonance reduces damping from 1.6 to 0.2.
        let g = (PI * cutoff / self.rate).tan();
        let damping = 1.6 - p.resonance * 1.4;

        let high = (input - (damping + g) * self.low_1 - self.low_2) / (1.0 + damping * g + g * g);
        let band = g * high + self.low_1;
        let low = g * band + self.low_2;

        // Update both integrator memories, bounding them at high resonance.
        self.low_1 = (2.0 * band - self.low_1).clamp(-4.0, 4.0);
        self.low_2 = (2.0 * low - self.low_2).clamp(-4.0, 4.0);

        // Apply note amplitude, then subtract a slow DC estimate (about 50 ms).
        // Limit the synth to 95% of full-scale before its distortion stage.
        let sound = low * self.envelope;
        approach(&mut self.dc, sound, 20.0 / self.rate);
        let sample = ((sound - self.dc) * p.level).clamp(-0.95, 0.95);

        self.distortion.sample(sample)
    }
}

/// Quadratic band-limited step correction over one sample on either side of an edge.
/// Softening waveform discontinuities reduces aliasing.
fn blep(phase: f32, step: f32) -> f32 {
    if phase < step {
        let t = phase / step;

        2.0 * t - t * t - 1.0
    } else if phase > 1.0 - step {
        let t = (phase - 1.0) / step;

        t * t + 2.0 * t + 1.0
    } else {
        0.0
    }
}

fn waveform(phase: f32, step: f32, morph: f32, warp: f32) -> f32 {
    let sine = (phase * TAU).sin();
    let triangle = 1.0 - 4.0 * (phase - 0.5).abs();
    let saw = phase * 2.0 - 1.0 - blep(phase, step);

    // Warp narrows the pulse duty cycle from 50% to 16%. Correct both edges.
    let width = 0.5 - warp * 0.34;
    let pulse = (if phase < width { 1.0 } else { -1.0 }) + blep(phase, step)
        - blep((phase - width).rem_euclid(1.0), step);

    // Crossfade between four adjacent waveforms. Stay just below index 3
    // so a full-pulse morph still has a valid next interpolation sample.
    let position = (morph * 3.0).min(2.99999);
    let waves = [sine, triangle, saw, pulse];
    let i = position as usize;

    waves[i] + (waves[i + 1] - waves[i]) * position.fract()
}
