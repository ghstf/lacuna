use std::f32::consts::{PI, TAU};

use rand::{RngExt, SeedableRng, rngs::SmallRng};

use crate::{
    dsp::{
        filter::low_pass_coefficient,
        smoothing::{approach, sample_coefficient},
    },
    music::rhythm::{LANES, Strike},
};

#[derive(Clone, Copy, Default)]
struct Voice {
    phase: [f32; 3],
    envelope: f32,
    attack: f32,
    velocity: f32,
    color: f32,
    noise_low: f32,
    residual: f32,
    last: f32,
    scrape: [f32; 2],
}

pub(super) struct Voices {
    rate: f32,
    voices: [[Voice; 2]; LANES],
    next: [usize; LANES],
    noise: SmallRng,
    decay: [f32; LANES],
    target_decay: [f32; LANES],
    smoothing: f32,
    attack: f32,
    noise_cut: f32,
    steal_fade: f32,
    scrape_attack: f32,
}

impl Voices {
    pub(super) fn new(rate: f32, decay: f32) -> Self {
        let mut voices = Self {
            rate,
            voices: [[Voice::default(); 2]; LANES],
            next: [0; LANES],
            noise: SmallRng::seed_from_u64(0xa73d_5129),
            decay: [0.0; LANES],
            target_decay: [0.0; LANES],
            // Smooth decay changes over 12 ms and soften attacks over 0.4 ms.
            smoothing: sample_coefficient(rate, 0.012),
            attack: sample_coefficient(rate, 0.0004),
            // Separate high-frequency noise; fade a stolen voice over 1.5 ms.
            noise_cut: low_pass_coefficient(rate, 1400.0),
            steal_fade: (-1.0 / (rate * 0.0015)).exp(),
            // Metal scrape has a slower 3 ms onset.
            scrape_attack: sample_coefficient(rate, 0.003),
        };
        voices.configure(decay);
        voices.decay = voices.target_decay;
        voices
    }

    pub(super) fn configure(&mut self, decay: f32) {
        // Four lane-specific decay ranges in seconds, with finer control of short tails.
        for (target, (short, long)) in self.target_decay.iter_mut().zip([
            (0.06, 0.7),
            (0.025, 0.48),
            (0.006, 0.14),
            (0.045, 0.9),
        ]) {
            *target = (-1.0 / (self.rate * (short + decay * decay * long))).exp();
        }
    }

    pub(super) fn strike(&mut self, hits: [Strike; LANES]) {
        for (lane, hit) in hits.into_iter().enumerate() {
            if hit.velocity <= 0.0 {
                continue;
            }

            let next = self.next[lane];
            // Alternate slots so a burst doesn't immediately cut off the previous hit.
            self.voices[lane][next] = Voice {
                envelope: 1.0,
                velocity: hit.velocity,
                color: hit.color,
                residual: self.voices[lane][next].last,
                ..Voice::default()
            };
            self.next[lane] = 1 - next;
        }
    }

    pub(super) fn sample(&mut self, tone: f32, corrosion: f32) -> [f32; 2] {
        let mut mix = [0.0; 2];

        for lane in 0..LANES {
            approach(
                &mut self.decay[lane],
                self.target_decay[lane],
                self.smoothing,
            );

            for voice in &mut self.voices[lane] {
                if voice.envelope < 0.00001 {
                    continue;
                }

                let noise = self.noise.random::<f32>() * 2.0 - 1.0;
                approach(&mut voice.noise_low, noise, self.noise_cut);
                let high = noise - voice.noise_low;
                // Kick pitch falls as its envelope decays; the metal and tick
                // lanes use fixed inharmonic frequencies with per-hit color.
                let base = match lane {
                    0 => (32.0 + tone * 45.0) * (1.0 + voice.envelope.powi(6) * 3.0),
                    1 => 180.0 + tone * 600.0 + voice.color * 250.0,
                    2 => 1600.0 + tone * 2600.0 + voice.color * 300.0,
                    // Slow, inharmonic contact chatter, rather than a pitched zap.
                    _ => 18.0 + tone * 47.0 + voice.color * 32.0,
                }
                .min(self.rate * 0.085);
                // Inharmonic partial ratios distinguish metallic hits from pitched notes.
                for (phase, ratio) in voice.phase.iter_mut().zip([1.0, 1.431, 2.317]) {
                    *phase = (*phase + base * ratio / self.rate).fract();
                }
                let [a, b, c] = voice.phase.map(|p| (TAU * p).sin());
                let raw = match lane {
                    0 => a * 0.9 + high * voice.envelope.powi(8) * (0.12 + corrosion * 0.2),
                    1 => a * 0.38 + b * 0.24 + c * 0.17 + high * (0.2 + corrosion * 0.4),
                    2 => a * b * c * 0.55 + high * 0.45,
                    _ => {
                        // Friction excites a broad metal resonance. The oscillators
                        // only interrupt the contact; none is an audible carrier.
                        let hz = 650.0 + tone * 2400.0 + voice.color * 700.0;
                        let g = (PI * hz / self.rate).tan();
                        let damping = 0.7 - corrosion * 0.35;
                        let excitation = (high - (damping + g) * voice.scrape[0] - voice.scrape[1])
                            / (1.0 + damping * g + g * g);
                        let band = g * excitation + voice.scrape[0];
                        let low = g * band + voice.scrape[1];
                        voice.scrape[0] = (2.0 * band - voice.scrape[0]).clamp(-4.0, 4.0);
                        voice.scrape[1] = (2.0 * low - voice.scrape[1]).clamp(-4.0, 4.0);
                        let contact = 0.2 + (0.5 + a * b * 0.5).powi(3) * 0.8;
                        ((high * 0.45 + band * 0.65) * contact * 3.5).tanh() * 0.85
                    }
                };

                // Saturation gain spans 1–10×, blended by corrosion.
                let dirt = (raw * (1.0 + corrosion * 9.0)).tanh() * 0.7;
                // Corrosion adds impact to the existing hit; it never schedules extra hits.
                let impact = 1.0 + corrosion * voice.envelope.powi(12) * 0.45;
                let sound = (raw + (dirt - raw) * corrosion * 0.75)
                    * impact
                    * voice.envelope
                    * voice.attack
                    * voice.velocity
                    + voice.residual;
                voice.residual *= self.steal_fade;
                voice.last = sound;

                // Fixed stereo placement gives each lane a distinct position.
                let pan = [-0.05, -0.35, 0.45, 0.25][lane];
                mix[0] += sound * (1.0 - pan) * 0.65;
                mix[1] += sound * (1.0 + pan) * 0.65;
                voice.envelope *= self.decay[lane];
                let attack = if lane == 3 {
                    self.scrape_attack
                } else {
                    self.attack
                };
                approach(&mut voice.attack, 1.0, attack);
            }
        }

        mix
    }
}
