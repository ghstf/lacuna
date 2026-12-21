use std::f32::consts::{PI, TAU};

use glam::Vec2;
use rand::{RngExt, SeedableRng, rngs::SmallRng};

use super::field::anchor;

pub(super) struct Wander {
    random: SmallRng,
    from: Vec2,
    destination: Vec2,
    elapsed: f32,
    duration: f32,
    hold: f32,
    last_mood: Option<usize>,
}

impl Wander {
    pub(super) fn new(at: Vec2, seed: u32) -> Self {
        let mut wander = Self {
            random: SmallRng::seed_from_u64(u64::from(seed)),
            from: at,
            destination: at,
            elapsed: 0.0,
            duration: 1.0,
            hold: 0.0,
            last_mood: None,
        };
        wander.restart(at);

        wander
    }

    pub(super) fn restart(&mut self, at: Vec2) {
        self.last_mood = None;
        self.choose(at);
    }

    fn choose(&mut self, at: Vec2) {
        self.from = at;

        if self.random.random_bool(0.12) {
            // Occasionally return towards the center for a blended, quieter passage.
            let angle = at.y.atan2(at.x) + self.random.random_range(-0.5..0.5);
            self.destination = Vec2::from_angle(angle) * self.random.random_range(0.10..0.30);
            self.hold = self.random.random_range(8.0..28.0);
            self.last_mood = None;
        } else {
            // Favor nearby and ambient emotions, avoiding the last destination.
            let bias = [1.3, 0.9, 0.3, 1.1, 1.5, 1.5];
            let weights: [f32; 6] = std::array::from_fn(|index| {
                if self.last_mood == Some(index) {
                    return 0.0;
                }

                bias[index] * (0.2 + 0.8 * (-at.distance_squared(anchor(index)) / 1.2).exp())
            });
            let mut pick = self.random.random_range(0.0..weights.iter().sum::<f32>());
            let mood = weights
                .iter()
                .position(|weight| {
                    pick -= weight;
                    pick < 0.0
                })
                .unwrap_or_else(|| weights.iter().rposition(|weight| *weight > 0.0).unwrap());
            let point = anchor(mood);
            let angle = point.y.atan2(point.x) + self.random.random_range(-0.28..0.28);
            let radius = if mood == 2 {
                self.random.random_range(0.38..0.66)
            } else {
                self.random.random_range(0.58..0.94)
            };

            self.destination = Vec2::from_angle(angle) * radius;
            self.hold = 6.0 + 20.0 * self.random.random::<f32>().powi(2);
            if mood == 2 {
                self.hold *= 0.65;
            }
            self.last_mood = Some(mood);
        }

        // Travel for roughly 14–50 bars, depending on how far apart the points are.
        self.elapsed = 0.0;
        self.duration =
            14.0 + 14.0 * at.distance(self.destination) + self.random.random_range(0.0..11.0);
    }

    fn point(&self) -> Vec2 {
        let progress = (self.elapsed / self.duration).clamp(0.0, 1.0);
        // Quintic smootherstep starts and stops with zero speed and acceleration.
        let t = progress.powi(3) * (10.0 + progress * (-15.0 + progress * 6.0));
        let from_radius = self.from.length();
        let radius = from_radius + (self.destination.length() - from_radius) * t;
        let to_angle = self.destination.y.atan2(self.destination.x);
        let from_angle = if from_radius <= f32::EPSILON {
            to_angle
        } else {
            self.from.y.atan2(self.from.x)
        };
        let turn = (to_angle - from_angle + PI).rem_euclid(TAU) - PI;

        Vec2::from_angle(from_angle + turn * t) * radius
    }

    pub(super) fn advance(&mut self, mut bars: f32) -> Vec2 {
        // Consume complete travel and hold stages even if a frame spans a boundary.
        while bars > 0.0 {
            if self.elapsed < self.duration {
                let step = bars.min(self.duration - self.elapsed);
                self.elapsed += step;
                bars -= step;
            } else if self.hold > 0.0 {
                let step = bars.min(self.hold);
                self.hold -= step;
                bars -= step;
            } else {
                self.choose(self.destination);
            }
        }

        self.point()
    }
}
