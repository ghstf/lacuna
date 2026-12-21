use rand::{RngExt, SeedableRng, rngs::SmallRng};

use crate::dsp::{eq::SourceEq, filter::OnePole, smoothing::approach};

use super::{NoiseParameters, band::Band, carrier::Carrier};

pub(super) struct Synth {
    rate: f32,
    carriers: [Carrier; 3],
    current: NoiseParameters,
    target: NoiseParameters,
    bands: [Band; 6],
    random: SmallRng,
    brown: f32,
    held: f32,
    tick: u32,
    harmonics: f32,
    distortion: f32,
    distortion_dc: OnePole,
    bass: OnePole,
    tone: OnePole,
    dc: OnePole,
    eq: SourceEq,
}

impl Synth {
    pub(super) fn new(sample_rate: u32, parameters: NoiseParameters, seed: u64) -> Self {
        let rate = sample_rate as f32;

        Self {
            rate,
            carriers: [
                Carrier::new(rate, parameters.timbre.rate_a, 0.0),
                Carrier::new(rate, parameters.timbre.rate_b, 0.33),
                Carrier::new(rate, parameters.timbre.rate_c, 0.67),
            ],
            current: parameters,
            target: parameters,
            bands: [95.0, 210.0, 460.0, 1050.0, 2500.0, 5800.0].map(|hz| Band::new(rate, hz)),
            random: SmallRng::seed_from_u64(seed),
            brown: 0.0,
            held: 0.0,
            tick: 0,
            harmonics: 0.0,
            distortion: 0.0,
            distortion_dc: OnePole::default(),
            bass: OnePole::default(),
            tone: OnePole::default(),
            dc: OnePole::default(),
            eq: SourceEq::new(rate, parameters.eq),
        }
    }

    pub(super) fn set_parameters(&mut self, parameters: NoiseParameters) {
        self.target = parameters;
        self.eq.configure(parameters.eq);
        let rates = [
            parameters.timbre.rate_a,
            parameters.timbre.rate_b,
            parameters.timbre.rate_c,
        ];
        for (carrier, rate) in self.carriers.iter_mut().zip(rates) {
            carrier.set_rate(self.rate, rate);
        }
    }

    pub(super) fn sample(&mut self) -> f32 {
        // Smooth the carrier and feedback settings at audio rate.
        self.current.timbre = self.current.timbre.interpolate(self.target.timbre, 0.002);
        approach(&mut self.current.level, self.target.level, 0.002);
        let p = self.current.timbre;

        let carriers = self.carriers.each_mut().map(Carrier::sample);

        let white = self.random.random_range(-1.0..1.0);
        self.brown = (self.brown + white * 0.045) * 0.99;
        self.tick = self.tick.wrapping_add(1);

        // Hold a random value for 63 samples; sparse crackle uses only the highest 4% of amplitudes.
        if self.tick.is_multiple_of(63) {
            self.held = white;
        }

        let textures = [
            white,
            self.brown * 2.5,
            self.held,
            if white.abs() > 0.96 { white } else { 0.0 },
            white * carriers[0] * carriers[1],
            self.held * carriers[0] + self.brown * carriers[2],
        ];
        let texture = p.texture * 5.0;
        let index = texture.floor() as usize;
        let noise =
            textures[index] + (textures[(index + 1).min(5)] - textures[index]) * texture.fract();

        // Mix discrete carrier signals with the noise composite, leaving headroom for feedback.
        let composite = (carriers.iter().sum::<f32>() * 0.27 + noise * 0.75).clamp(-1.0, 1.0);
        let dry = (carriers[0] * p.mix_a
            + carriers[1] * p.mix_b
            + carriers[2] * p.mix_c
            + composite * p.composite)
            * 0.27;
        let filter_input = (dry + self.harmonics * p.harmonic_feedback * 2.6).tanh();
        let bands = [
            p.band_95,
            p.band_210,
            p.band_460,
            p.band_1050,
            p.band_2500,
            p.band_5800,
        ];
        self.harmonics = self
            .bands
            .iter_mut()
            .zip(bands)
            .map(|(band, level)| band.process(filter_input) * level)
            .sum::<f32>()
            .tanh();

        let mix = dry * 0.55 + self.harmonics * 0.65;

        // Saturated feedback has an internal DC blocker so the distortion cannot latch silently.
        let feedback = self.distortion - self.distortion_dc.value();
        let driven = ((mix + feedback * p.drive_feedback * 1.45) * (1.0 + p.drive * 17.0)).tanh();
        self.distortion = driven;
        self.distortion_dc
            .process(driven, (120.0 / self.rate).min(1.0));

        // Two rate-scaled low-pass estimates separate the low body and upper texture.
        let bass = self.bass.process(driven, (1200.0 / self.rate).min(0.5));
        let tone = self.tone.process(driven, (11000.0 / self.rate).min(0.7));
        let shaped = bass * p.low_tone * 1.5 + (tone - bass) * p.high_tone * 1.5;
        let dc = self.dc.process(shaped, (65.0 / self.rate).min(1.0));

        self.eq.sample(shaped - dc) * self.current.level
    }
}
