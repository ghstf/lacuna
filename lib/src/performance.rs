pub mod field;
pub mod gesture;
pub mod identity;
pub mod sound;
mod wander;

use rand::{RngExt, SeedableRng, rngs::SmallRng};

use crate::{
    config::{BassConfig, BassFamilies, BassFamilyShape, FamilyRange},
    voices::bass::timbre::BassTimbre,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BassFamily {
    #[default]
    Round,
    Rubber,
    Reed,
    Buzz,
}

impl BassFamily {
    pub const ALL: [Self; 4] = [Self::Round, Self::Rubber, Self::Reed, Self::Buzz];

    pub fn name(self) -> &'static str {
        match self {
            Self::Round => "Round",
            Self::Rubber => "Rubber",
            Self::Reed => "Reed",
            Self::Buzz => "Buzz",
        }
    }
}

pub struct BassPerformance {
    families: BassFamilies,
    family: BassFamily,
    random: SmallRng,
    from_trim: BassTimbre,
    current_trim: BassTimbre,
    baseline: BassTimbre,
    target_trim: BassTimbre,
    elapsed: f32,
    duration: f32,
}

impl BassPerformance {
    pub fn new(config: &BassConfig, seed: u32) -> Self {
        let initial = BassTimbre::new(config.parameters, config.distortion);

        Self {
            families: config.families,
            family: BassFamily::default(),
            random: SmallRng::seed_from_u64(u64::from(seed)),
            from_trim: BassTimbre::default(),
            current_trim: BassTimbre::default(),
            target_trim: BassTimbre::default(),
            baseline: initial,
            elapsed: config.transition_bars,
            duration: config.transition_bars,
        }
    }

    pub fn family(&self) -> BassFamily {
        self.family
    }

    pub fn current(&self) -> BassTimbre {
        self.baseline.offset(self.current_trim)
    }

    pub fn set_baseline(&mut self, baseline: BassTimbre) {
        self.baseline = baseline;
    }

    pub fn is_transitioning(&self) -> bool {
        self.elapsed < self.duration
    }

    pub fn select(&mut self, family: BassFamily) {
        self.family = family;
        self.from_trim = self.current_trim;
        let shape = match family {
            BassFamily::Round => self.families.round,
            BassFamily::Rubber => self.families.rubber,
            BassFamily::Reed => self.families.reed,
            BassFamily::Buzz => self.families.buzz,
        };

        // Family targets become persistent, unclipped offsets from the current mood.
        self.target_trim = sample_family(shape, &mut self.random).difference(self.baseline);
        self.elapsed = 0.0;
    }

    pub fn morph(&mut self) {
        self.select(self.family);
    }

    pub fn advance(&mut self, bars: f32) {
        if !self.is_transitioning() || !bars.is_finite() || bars <= 0.0 {
            return;
        }

        self.elapsed = (self.elapsed + bars).min(self.duration);

        if self.elapsed == self.duration {
            self.current_trim = self.target_trim;
        } else {
            // Cubic smoothstep has zero velocity at both ends of the ramp.
            let t = self.elapsed / self.duration;
            let amount = t * t * (3.0 - 2.0 * t);

            self.current_trim = self.from_trim.interpolate(self.target_trim, amount);
        }
    }
}

fn sample_family(shape: BassFamilyShape, random: &mut SmallRng) -> BassTimbre {
    // Uniform exploration within center ± radius, bounded at the control limits.
    let mut sample = |range: FamilyRange| {
        (range.center + random.random_range(-1.0..1.0) * range.radius).clamp(0.0, 1.0)
    };

    BassTimbre {
        morph: sample(shape.morph),
        warp: sample(shape.warp),
        sub: sample(shape.sub),
        filter: sample(shape.filter),
        resonance: sample(shape.resonance),
        glide: sample(shape.glide),
        release: sample(shape.release),
        drive: sample(shape.drive),
    }
}
