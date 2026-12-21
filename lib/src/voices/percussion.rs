use serde::Deserialize;

use crate::{
    dsp::smoothing::{approach, sample_coefficient},
    music::{clock::ClockFrame, rhythm::Rhythm},
};

mod hits;

use hits::Voices;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PercussionParameters {
    pub density: f32,
    pub fracture: f32,
    pub evolve: f32,
    pub tone: f32,
    pub decay: f32,
    pub corrosion: f32,
    pub level: f32,
}

impl Default for PercussionParameters {
    fn default() -> Self {
        Self {
            density: 0.28,
            fracture: 0.12,
            evolve: 0.12,
            tone: 0.15,
            decay: 0.35,
            corrosion: 0.40,
            level: 0.62,
        }
    }
}

impl PercussionParameters {
    pub(crate) fn continuous(&self) -> [(&'static str, f32); 7] {
        [
            ("density", self.density),
            ("fracture", self.fracture),
            ("evolve", self.evolve),
            ("tone", self.tone),
            ("decay", self.decay),
            ("corrosion", self.corrosion),
            ("level", self.level),
        ]
    }
}

pub struct Percussion {
    rhythm: Rhythm,
    voices: Voices,
    parameters: PercussionParameters,
    target: PercussionParameters,
    smoothing: f32,
    gate: f32,
    dc: [f32; 2],
    dc_step: f32,
    kick: f32,
    kick_release: f32,
}

impl Percussion {
    pub fn new(sample_rate: u32, parameters: PercussionParameters, seed: u32) -> Self {
        let rate = sample_rate as f32;
        let voices = Voices::new(rate, parameters.decay);

        Self {
            rhythm: Rhythm::new(seed),
            voices,
            parameters,
            target: parameters,
            // Twelve-millisecond control and audition gain smoothing.
            smoothing: sample_coefficient(rate, 0.012),
            gate: 0.0,
            dc: [0.0; 2],
            dc_step: 30.0 / rate,
            kick: 0.0,
            // Separate 120 ms kick envelope for instrument-bus ducking.
            kick_release: (-1.0 / (rate * 0.120)).exp(),
        }
    }

    pub fn regenerate(&mut self) {
        self.rhythm.regenerate();
    }

    pub fn set_parameters(&mut self, target: PercussionParameters) {
        self.target = target;

        // Decay coefficients smooth inside the hit bank.
        if self.parameters.decay != target.decay {
            self.voices.configure(target.decay);
            self.parameters.decay = target.decay;
        }
    }

    pub fn sample(&mut self, clock: ClockFrame, enabled: bool) -> ([f32; 2], f32) {
        let step = |current: &mut f32, target: f32| approach(current, target, self.smoothing);
        step(&mut self.parameters.density, self.target.density);
        step(&mut self.parameters.fracture, self.target.fracture);
        step(&mut self.parameters.evolve, self.target.evolve);
        step(&mut self.parameters.tone, self.target.tone);
        step(&mut self.parameters.corrosion, self.target.corrosion);
        step(&mut self.parameters.level, self.target.level);

        approach(&mut self.gate, f32::from(enabled), self.smoothing);

        let p = self.parameters;
        let strikes = self.rhythm.tick(clock, p.density, p.fracture, p.evolve);
        if enabled {
            self.kick = self.kick.max(strikes[0].velocity);
            self.voices.strike(strikes);
        }

        let level = p.level * self.gate;
        let key = self.kick * level;
        self.kick *= self.kick_release;

        let sound = self.voices.sample(p.tone, p.corrosion);
        let frame = std::array::from_fn(|channel| {
            approach(&mut self.dc[channel], sound[channel], self.dc_step);
            let output = (sound[channel] - self.dc[channel]).tanh() * 0.88 * level;

            if output.abs() < 1e-12 { 0.0 } else { output }
        });

        (frame, key)
    }
}
