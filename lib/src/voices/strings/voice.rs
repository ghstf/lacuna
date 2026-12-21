use std::f32::consts::TAU;

use rand::{RngExt, SeedableRng, rngs::SmallRng};

use crate::dsp::{delay::Delay, filter::OnePole, pitch::midi_to_hz, smoothing::approach};

use super::StringTimbre;

pub(super) struct Voice {
    line: Delay,
    pub(super) id: Option<u16>,
    pub(super) age: u64,
    pub(super) released: bool,
    hz: f32,
    velocity: f32,
    excitation: usize,
    noise: OnePole,
    filtered: OnePole,
    random: SmallRng,
    drift: f32,
    energy: f32,
}

impl Voice {
    pub(super) fn new(rate: f32, seed: u64) -> Self {
        Self {
            // Reserve a period at 16 Hz, including fractional-delay headroom.
            line: Delay::new((rate / 16.0).ceil() as usize + 4),
            id: None,
            age: 0,
            released: false,
            hz: 440.0,
            velocity: 0.0,
            excitation: 0,
            noise: OnePole::default(),
            filtered: OnePole::default(),
            random: SmallRng::seed_from_u64(seed),
            drift: 0.0,
            energy: 0.0,
        }
    }

    pub(super) fn pluck(&mut self, id: u16, note: u8, velocity: f32, rate: f32) {
        self.line.clear();
        self.id = Some(id);
        self.hz = midi_to_hz(f32::from(note.min(127))).clamp(20.0, rate * 0.2);
        self.velocity = velocity.clamp(0.0, 1.0);
        self.age = 0;
        self.released = false;

        // Excite the string with noise for approximately one period.
        self.excitation = (rate / self.hz).ceil() as usize;
        self.noise = OnePole::default();
        self.filtered = OnePole::default();
        self.energy = 0.0;
    }

    pub(super) fn sample(&mut self, rate: f32, p: StringTimbre, damping: f32, seconds: f32) -> f32 {
        let Some(id) = self.id else {
            return 0.0;
        };

        self.age += 1;
        self.drift = (self.drift + 4.0 / rate).fract();

        // Tension scales a 35-cent onset bend (90 ms decay) and 3-cent, 4 Hz drift.
        let bend = p.tension
            * (35.0 * (-(self.age as f32) / (rate * 0.09)).exp() + 3.0 * (self.drift * TAU).sin());
        let detune = (f32::from(id & 0x7fff) * 2.39996).sin() * p.detune * 18.0;
        let hz = self.hz * 2.0_f32.powf((bend + detune) / 1200.0);
        let period = rate / hz;

        // Compensate the low-pass phase delay so changes to material retain pitch.
        let delay = (period - (1.0 - damping) / damping).max(2.0);
        let wave = self.line.tap(delay);
        let filtered = self.filtered.process(wave, damping);
        let decay = if self.released {
            seconds.min(0.09 + p.decay * 0.28)
        } else {
            seconds
        };

        // Feedback drops by 60 dB over the selected decay time.
        let feedback = 10.0_f32.powf(-3.0 * period / (rate * decay));
        let excitation = if self.excitation > 0 {
            self.excitation -= 1;
            let white = self.random.random_range(-1.0..1.0);
            let noise = self.noise.process(white, 0.04 + p.attack * 0.96);

            noise * self.velocity * (0.3 + p.attack * 0.7)
        } else {
            0.0
        };

        self.line.push(filtered * feedback + excitation);
        approach(&mut self.energy, wave.abs(), (100.0 / rate).min(1.0));

        // Retire silent strings after 200 ms, allowing the initial excitation to settle.
        if self.age > (rate * 0.2) as u64 && self.energy < 1e-6 {
            self.id = None;
        }

        wave
    }
}
