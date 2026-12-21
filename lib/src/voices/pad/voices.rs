use std::f32::consts::TAU;

use crate::notes::NoteMessage;

use super::PadTimbre;

#[derive(Clone, Copy, Default)]
struct Voice {
    active: bool,
    gate: bool,
    id: u16,
    hz: f32,
    pitch: f32,
    velocity: f32,
    envelope: f32,
    phase: [f32; 8],
    seed: f32,
    residual: [f32; 2],
    last: [f32; 2],
}

pub(super) struct Voices {
    voices: [Voice; 24],
    rate: f32,
    attack: f32,
    release: f32,
    target_attack: f32,
    target_release: f32,
    smoothing: f32,
    energy: f32,
    steal_fade: f32,
}

impl Voices {
    pub(super) fn new(rate: f32, p: PadTimbre) -> Self {
        let mut bank = Self {
            voices: [Voice::default(); 24],
            rate,
            attack: 0.0,
            release: 0.0,
            target_attack: 0.0,
            target_release: 0.0,
            // Smooth attack and release coefficients over 12 ms.
            smoothing: 1.0 - (-1.0 / (rate * 0.012)).exp(),
            energy: 0.0,
            // Fade the residual of a stolen voice over 1.5 ms.
            steal_fade: (-1.0 / (rate * 0.0015)).exp(),
        };

        bank.configure(p.bloom, p.fade);
        bank.attack = bank.target_attack;
        bank.release = bank.target_release;

        bank
    }

    pub(super) fn configure(&mut self, bloom: f32, fade: f32) {
        // Bloom reaches 90% in 20 ms–4.02 s; fade reaches -60 dB in 0.2–8.2 s.
        self.target_attack = 1.0 - (-2.3 / (self.rate * (0.02 + bloom * bloom * 4.0))).exp();
        self.target_release = (-6.9 / (self.rate * (0.2 + fade * fade * 8.0))).exp();
    }

    pub(super) fn note(&mut self, message: NoteMessage) {
        match message {
            NoteMessage::On { id, note, velocity } if velocity.is_finite() && velocity > 0.0 => {
                // A released voice keeps its old pitch and fades out while a new
                // attack blooms in, even when the chord controller reuses its ID.
                let same = self
                    .voices
                    .iter()
                    .position(|v| v.active && v.gate && v.id == id);
                let index = same
                    .or_else(|| self.voices.iter().position(|v| !v.active))
                    .unwrap_or_else(|| {
                        self.voices
                            .iter()
                            .enumerate()
                            .min_by(|(_, a), (_, b)| a.envelope.total_cmp(&b.envelope))
                            .unwrap()
                            .0
                    });

                // Derive stable note-specific oscillator phases from identity and pitch.
                let seed = (f32::from(id).mul_add(0.618_034, f32::from(note) * 0.037)).fract();

                if same.is_none() {
                    let residual = self.voices[index].last;
                    self.voices[index] = Voice {
                        phase: std::array::from_fn(|i| (seed + i as f32 * 0.173).fract()),
                        seed,
                        residual,
                        ..Voice::default()
                    };
                }

                let voice = &mut self.voices[index];
                voice.id = id;
                // MIDI 69 is A4 at 440 Hz; twelve semitones double frequency.
                voice.hz = 440.0 * 2.0_f32.powf((f32::from(note.min(127)) - 69.0) / 12.0);

                if !voice.active {
                    voice.pitch = voice.hz;
                }

                voice.velocity = velocity.min(1.0);
                voice.active = true;
                voice.gate = true;
            }
            NoteMessage::Off { id } | NoteMessage::On { id, .. } => {
                for voice in &mut self.voices {
                    if voice.id == id {
                        voice.gate = false;
                    }
                }
            }
            NoteMessage::AllOff => {
                for voice in &mut self.voices {
                    voice.gate = false;
                }
            }
        }
    }

    pub(super) fn sample(&mut self, p: &PadTimbre, motion: f32, octave: f32) -> ([f32; 2], f32) {
        self.attack += (self.target_attack - self.attack) * self.smoothing;
        self.release += (self.target_release - self.release) * self.smoothing;

        let mut mix = [0.0; 2];
        let mut energy = 0.0;

        for voice in &mut self.voices {
            if !voice.active {
                continue;
            }

            if voice.gate {
                voice.envelope += (1.0 - voice.envelope) * self.attack;
            } else {
                voice.envelope *= self.release;
            }

            if !voice.gate && voice.envelope < 0.00001 {
                voice.active = false;
                continue;
            }

            // Two slow sinusoids produce subtle, note-specific pitch drift.
            let drift = (motion * TAU + voice.seed * TAU).sin() * 0.65
                + (motion * TAU * 0.61 + voice.seed * 9.2).sin() * 0.35;

            // Keep the fundamental below 12% of sample rate for its higher harmonics.
            let target = (voice.hz * octave).min(self.rate * 0.12);
            voice.pitch += (target - voice.pitch) * self.smoothing;
            let hz = voice.pitch * (1.0 + drift * p.drift * 0.007);
            let spread = 0.0006 + p.detune * p.detune * 0.018;

            // Detuned fundamentals and higher harmonics form eight independent oscillators.
            let ratios = [
                1.0,
                1.0 - spread,
                1.0 + spread,
                2.0,
                3.0,
                1.0 + spread * (1.0 + p.clash * 4.0),
                2.0 * (1.0 - spread * 0.45),
                4.0 * (1.0 + spread * 0.35),
            ];

            for (phase, ratio) in voice.phase.iter_mut().zip(ratios) {
                *phase = (*phase + hz * ratio / self.rate).fract();
            }

            let [center, left, right, octave, fifth, clash, halo, sheen] =
                voice.phase.map(|p| (TAU * p).sin());

            // A warm harmonic core stays present while upper layers bloom later.
            let body = center * (1.0 - p.unison * 0.28) + octave * 0.12 + fifth * 0.045;
            let shimmer = (octave * 0.14 + halo * 0.20) * p.shimmer + sheen * p.glass * 0.10;
            let glass = fifth * p.glass * (0.08 + p.color * 0.14);

            // Close inharmonic frequencies create slow beating.
            let beating = clash * p.clash * p.clash * 0.18;
            let tremble = 1.0 - p.swarm * 0.22 + drift * p.swarm * 0.16;
            let gain = voice.envelope * voice.velocity * tremble * 0.68;
            let base = body + glass + (shimmer + beating) * voice.envelope;
            let side = p.unison * 0.60;
            let ensemble = [base + left * side, base + right * side];

            for channel in 0..2 {
                let sample = ensemble[channel] * gain + voice.residual[channel];
                voice.last[channel] = sample;
                voice.residual[channel] *= self.steal_fade;
                mix[channel] += sample;
            }

            energy += voice.envelope * voice.envelope;
        }

        // Smooth polyphony compensation to keep large chords at a similar level.
        self.energy += (energy - self.energy) * self.smoothing;
        let compensate = (1.0 + self.energy * 0.5).sqrt().recip();

        (mix.map(|sample| sample * compensate), self.energy.min(1.0))
    }
}
