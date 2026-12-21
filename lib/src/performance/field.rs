use std::f32::consts::{FRAC_PI_2, TAU};

use glam::Vec2;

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

pub struct EmotionField {
    position: Vec2,
    target: Vec2,
    wander: Wander,
    dragging: bool,
    idle_bars: f32,
    resume_bars: f32,
    follow_seconds: f32,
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
        }
    }

    pub fn position(&self) -> Vec2 {
        self.position
    }

    pub fn target(&self) -> Vec2 {
        self.target
    }

    pub fn wandering(&self) -> bool {
        !self.dragging && self.idle_bars == 0.0
    }

    pub fn drag(&mut self, position: Vec2) {
        if position.is_finite() {
            self.dragging = true;
            self.target = position.clamp_length_max(1.0);
            self.idle_bars = self.resume_bars;
        }
    }

    pub fn release(&mut self) {
        self.dragging = false;
    }

    pub fn advance(&mut self, bars: f32, seconds: f32) {
        if !bars.is_finite() || !seconds.is_finite() || bars < 0.0 || seconds < 0.0 {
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
