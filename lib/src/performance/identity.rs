use rand::{RngExt, SeedableRng, rngs::SmallRng};

use crate::{
    config::{Config, identity::IdentityFamilies},
    music::harmony::{HarmonyIdentity, Key, Palette, Scale},
    performance::{BassFamily, BassPerformance, sound::SoundTargets},
};

mod ramp;

use ramp::Ramp;

pub struct Identity {
    bass: BassPerformance,
    percussion: Ramp<3>,
    pad: Ramp<11>,
    strings: Ramp<10>,
    noise: Ramp<8>,
    noise_rates: [f32; 3],
    bell: Ramp<4>,
    families: IdentityFamilies,
    selected: [usize; 6],
    random: SmallRng,
    scales: Vec<Scale>,
    harmony: HarmonyIdentity,
    revision: u32,
    morph_remaining: f32,
    morph_strength: f32,
    duration: f32,
    seconds_per_bar: f32,
}

impl Identity {
    pub fn new(config: &Config, seed: u32) -> Self {
        let duration = config.bass.transition_bars;
        let key = Key::select(&config.music.scales, u64::from(seed) ^ 0x6b65_7900);

        Self {
            bass: BassPerformance::new(&config.bass, seed),
            percussion: Ramp::new(duration),
            pad: Ramp::new(duration),
            strings: Ramp::new(duration),
            noise: Ramp::new(duration),
            noise_rates: [
                config.noise.parameters.timbre.rate_a,
                config.noise.parameters.timbre.rate_b,
                config.noise.parameters.timbre.rate_c,
            ],
            bell: Ramp::new(duration),
            families: config.identity,
            selected: [0; 6],
            random: SmallRng::seed_from_u64(u64::from(seed) ^ 0x6964_656e),
            scales: config.music.scales.clone(),
            harmony: HarmonyIdentity {
                key,
                register: config.music.register,
                palette: if key.scale == Scale::Major {
                    Palette::Luminous
                } else {
                    Palette::Minor
                },
            },
            revision: 0,
            morph_remaining: 0.0,
            morph_strength: 0.0,
            duration,
            seconds_per_bar: 240.0 / config.music.tempo,
        }
    }

    pub fn families(&self) -> [usize; 6] {
        self.selected
    }

    pub fn harmony(&self) -> HarmonyIdentity {
        self.harmony
    }

    pub fn is_transitioning(&self) -> bool {
        self.bass.is_transitioning()
            || self.percussion.active()
            || self.pad.active()
            || self.strings.active()
            || self.noise.active()
            || self.bell.active()
    }

    pub fn morph_strength(&self) -> f32 {
        self.morph_strength
    }

    pub fn morph(&mut self, baseline: &SoundTargets) {
        // All 63 nonempty subsets have equal probability.
        let mask = self.random.random_range(1..64);
        self.retarget(baseline, mask);
        self.morph_remaining = self.duration;
    }

    pub fn rebirth(&mut self, baseline: &SoundTargets) {
        self.morph_remaining = 0.0;
        self.morph_strength = 0.0;

        for family in &mut self.selected {
            *family = (*family + self.random.random_range(1..4)) % 4;
        }

        let old = self.harmony.key;
        let scale = self.scales[self.random.random_range(0..self.scales.len())];
        let relative = if old.scale == Scale::Major { 9 } else { 3 };
        let interval = if old.scale == scale {
            [5, 7][self.random.random_range(0..2)]
        } else {
            [5, 7, relative][self.random.random_range(0..3)]
        };
        self.harmony = HarmonyIdentity {
            key: Key {
                tonic: (old.tonic + interval) % 12,
                scale,
            },
            register: self.random.random_range(1..=2),
            palette: if scale == Scale::Major {
                Palette::Luminous
            } else {
                [Palette::Minor, Palette::Suspended, Palette::Hollow]
                    [self.random.random_range(0..3)]
            },
        };
        self.revision = self.revision.wrapping_add(1);
        self.retarget(baseline, 63);
    }

    fn retarget(&mut self, baseline: &SoundTargets, mask: u8) {
        if mask & 1 != 0 {
            self.bass.set_baseline(baseline.bass);
            self.bass.select(BassFamily::ALL[self.selected[0]]);
        }
        if mask & 2 != 0 {
            self.percussion.target_percussion(
                baseline,
                self.families.percussion[self.selected[1]],
                &mut self.random,
            );
        }
        if mask & 4 != 0 {
            self.pad.target_pad(
                baseline,
                self.families.pad[self.selected[2]],
                &mut self.random,
            );
        }
        if mask & 8 != 0 {
            self.strings.target_strings(
                baseline,
                self.families.strings[self.selected[3]],
                &mut self.random,
            );
        }
        if mask & 16 != 0 {
            let family = self.families.noise[self.selected[4]];
            // Send fixed frequency targets to the audio-thread crossfaders.
            self.noise_rates = [family.rate_a, family.rate_b, family.rate_c].map(|range| {
                (range.center + self.random.random_range(-1.0..1.0) * range.radius).clamp(0.0, 1.0)
            });
            self.noise.target_noise(baseline, family, &mut self.random);
        }
        if mask & 32 != 0 {
            self.bell.target_bell(
                baseline,
                self.families.bell[self.selected[5]],
                &mut self.random,
            );
        }
    }

    pub fn advance(&mut self, mut targets: SoundTargets, bars: f32) -> SoundTargets {
        let bars = if bars.is_finite() { bars.max(0.0) } else { 0.0 };
        self.morph_remaining = (self.morph_remaining - bars).max(0.0);
        // Rise over 800 ms and fade over the final two seconds of the gesture.
        self.morph_strength = (self.morph_strength + bars * self.seconds_per_bar / 0.8)
            .min(1.0)
            .min(self.morph_remaining * self.seconds_per_bar / 2.0);

        self.bass.set_baseline(targets.bass);
        self.bass.advance(bars);
        self.percussion.advance(bars);
        self.pad.advance(bars);
        self.strings.advance(bars);
        self.noise.advance(bars);
        self.bell.advance(bars);

        targets.bass = self.bass.current();
        self.percussion.apply_percussion(&mut targets);
        self.pad.apply_pad(&mut targets);
        self.strings.apply_strings(&mut targets);
        self.noise.apply_noise(&mut targets);
        let [rate_a, rate_b, rate_c] = self.noise_rates;
        targets.noise.parameters.timbre.rate_a = rate_a;
        targets.noise.parameters.timbre.rate_b = rate_b;
        targets.noise.parameters.timbre.rate_c = rate_c;
        self.bell.apply_bell(&mut targets);
        targets.identity = Some(self.harmony);
        targets.identity_revision = self.revision;

        targets
    }
}
