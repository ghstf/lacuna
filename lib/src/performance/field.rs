use std::f32::consts::{FRAC_PI_2, TAU};

use glam::Vec2;
use rand::{RngExt, SeedableRng, rngs::SmallRng};

use crate::{config::EmotionConfig, dsp::smoothing::coefficient};

use super::wander::Wander;

pub const MOODS: [&str; 6] = ["Grief", "Dread", "Panic", "Bloom", "Void", "Dream"];

pub fn anchor(index: usize) -> Vec2 {
    // Palette order is independent of the clockwise visual order.
    let slot = [0, 1, 2, 3, 5, 4][index];

    Vec2::from_angle(-FRAC_PI_2 + slot as f32 * TAU / 6.0)
}

pub fn weights(position: Vec2) -> [f32; 6] {
    // Inverse fourth-power distance gives each region a focused center while
    // keeping the middle an equal blend. The floor avoids division by zero.
    let weights = std::array::from_fn(|index| {
        1.0 / position
            .distance_squared(anchor(index))
            .max(0.00001)
            .powi(2)
    });
    let total: f32 = weights.iter().sum();

    weights.map(|weight| weight / total)
}

struct Coil {
    position: Vec2,
    target: Vec2,
    destination: Vec2,
    elapsed: f32,
    duration: f32,
}

pub struct EmotionField {
    position: Vec2,
    target: Vec2,
    wander: Wander,
    dragging: bool,
    idle_bars: f32,
    resume_bars: f32,
    follow_seconds: f32,
    coil: Option<Coil>,
    rebirth_random: SmallRng,
    arrival: Option<(Vec2, f32)>,
}

impl EmotionField {
    pub fn new(config: EmotionConfig, seed: u32) -> Self {
        let position = Vec2::ZERO;

        Self {
            position,
            target: position,
            wander: Wander::new(position, seed),
            dragging: false,
            idle_bars: 0.0,
            resume_bars: config.resume_bars,
            follow_seconds: config.follow_seconds,
            coil: None,
            rebirth_random: SmallRng::seed_from_u64(u64::from(seed) ^ 0x7265_6269),
            arrival: None,
        }
    }

    pub fn position(&self) -> Vec2 {
        self.position
    }

    pub fn target(&self) -> Vec2 {
        self.target
    }

    pub fn wandering(&self) -> bool {
        !self.dragging && self.idle_bars == 0.0 && self.coil.is_none()
    }

    pub fn drag(&mut self, position: Vec2) {
        if position.is_finite() {
            self.coil = None;
            self.arrival = None;
            self.dragging = true;
            self.target = position.clamp_length_max(1.0);
            self.idle_bars = self.resume_bars;
        }
    }

    fn random_destination(&mut self) -> Vec2 {
        let angle = self.rebirth_random.random_range(0.0..TAU);
        // Square-root radius samples the disk uniformly by area.
        let radius = self.rebirth_random.random::<f32>().sqrt();

        Vec2::from_angle(angle) * radius
    }

    pub fn opening(&mut self) {
        let previous = self.position;
        self.position = self.random_destination();
        self.target = self.position;
        self.arrival = Some((previous, 0.0));
        self.coil = None;
        self.dragging = false;
        self.idle_bars = 0.0;
        self.wander.restart(self.position);
    }

    pub fn rebirth(&mut self, duration: f32) {
        self.dragging = false;
        self.arrival = None;
        self.coil = Some(Coil {
            position: self.position,
            target: self.target,
            destination: self.random_destination(),
            elapsed: 0.0,
            duration,
        });
    }

    pub fn arrival_progress(&self) -> Option<f32> {
        self.arrival
            .map(|(_, elapsed)| (elapsed / 2.4).clamp(0.0, 1.0))
    }

    /// Visual movement is independent of the opening's musical destination.
    pub fn appearance(&self) -> (Vec2, f32) {
        if let Some((previous, elapsed)) = self.arrival {
            let progress = (elapsed / 2.4).clamp(0.0, 1.0);
            let strength = (2.0 * progress - 1.0).abs();
            let position = if progress < 0.5 {
                previous
            } else {
                self.position
            };

            return (position, strength);
        }

        (self.position, 1.0)
    }

    /// Sample the recent portion of the Rebirth spiral, from tail to lifeform.
    pub fn rebirth_trail(&self) -> Option<([Vec2; 49], f32)> {
        let coil = self.coil.as_ref()?;
        let progress = coil.elapsed / coil.duration;
        let start = (progress - 0.32).max(0.0);

        let points = std::array::from_fn(|index| {
            let t = start + (progress - start) * index as f32 / 48.0;
            coil_point(coil.position, coil.destination, t)
        });
        // Fade in and out during the first and final bar to avoid a sudden edge.
        let opacity = coil
            .elapsed
            .min(coil.duration - coil.elapsed)
            .clamp(0.0, 1.0);

        Some((points, opacity))
    }

    pub fn release(&mut self) {
        self.dragging = false;
    }

    pub fn advance(&mut self, bars: f32, seconds: f32) {
        if !bars.is_finite() || !seconds.is_finite() || bars < 0.0 || seconds < 0.0 {
            return;
        }

        if let Some((previous, elapsed)) = self.arrival {
            let elapsed = elapsed + seconds;
            self.arrival = (elapsed < 2.4).then_some((previous, elapsed));
        }

        if let Some(coil) = &mut self.coil {
            coil.elapsed = (coil.elapsed + bars).min(coil.duration);
            let t = coil.elapsed / coil.duration;
            self.position = coil_point(coil.position, coil.destination, t);
            self.target = coil_point(coil.target, coil.destination, t);

            if coil.elapsed >= coil.duration {
                self.coil = None;
                self.idle_bars = 0.0;
                self.wander.restart(self.target);
            }

            return;
        }

        if !self.dragging {
            let paused = bars.min(self.idle_bars);
            self.idle_bars -= paused;

            if paused > 0.0 && self.idle_bars == 0.0 {
                self.wander.restart(self.target);
            }

            if self.idle_bars == 0.0 {
                self.target = self.wander.advance(bars - paused);
            }
        }

        // Sound trails the target independently of the wandering journey.
        let amount = coefficient(seconds, self.follow_seconds);
        self.position = self.position.lerp(self.target, amount);
    }
}

// Interpolate in polar coordinates so the spiral stays within the field.
fn coil_point(position: Vec2, destination: Vec2, t: f32) -> Vec2 {
    if t <= 0.0 {
        return position;
    }
    if t >= 1.0 {
        return destination;
    }

    let progress = t * t * (3.0 - 2.0 * t);
    let from_angle = position.to_angle();
    let to_angle = destination.to_angle();
    let turn = (to_angle - from_angle).rem_euclid(TAU);
    let radius = position.length() + (destination.length() - position.length()) * progress;

    Vec2::from_angle(from_angle + turn * progress) * radius
}
