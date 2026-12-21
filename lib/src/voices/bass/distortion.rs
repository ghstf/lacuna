use std::f32::consts::TAU;

use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DistortionParameters {
    pub drive: f32,
    pub dirty: f32,
    pub direct: f32,
    pub clean_pass: f32,
    pub low: f32,
    pub high: f32,
    pub headroom: f32,
    pub enabled: bool,
}

impl Default for DistortionParameters {
    fn default() -> Self {
        Self {
            drive: 0.5,
            dirty: 0.55,
            direct: 0.7,
            clean_pass: 0.15,
            low: 0.5,
            high: 0.5,
            headroom: 0.5,
            enabled: true,
        }
    }
}

impl DistortionParameters {
    pub(crate) fn continuous(&self) -> [(&'static str, f32); 7] {
        [
            ("drive", self.drive),
            ("dirty", self.dirty),
            ("direct", self.direct),
            ("clean_pass", self.clean_pass),
            ("low", self.low),
            ("high", self.high),
            ("headroom", self.headroom),
        ]
    }
}

/// Parallel clean and clipped signal paths.
pub(super) struct Distortion {
    rate: f32,
    parameters: DistortionParameters,
    target_drive: f32,
    smoothing: f32,
    clean: [f32; 2],
    low: f32,
    mid: f32,
    dirty_low: f32,
    dirty_upper: f32,
    previous: f32,
    anti_alias: [f32; 2],
    dc: f32,
}

impl Distortion {
    pub(super) fn new(sample_rate: u32, parameters: DistortionParameters) -> Self {
        Self {
            rate: sample_rate as f32,
            parameters,
            target_drive: parameters.drive,
            // The original distortion smooths controls over a 12 ms time constant.
            smoothing: 1.0 - (-1.0 / (sample_rate as f32 * 0.012)).exp(),
            clean: [0.0; 2],
            low: 0.0,
            mid: 0.0,
            dirty_low: 0.0,
            dirty_upper: 0.0,
            previous: 0.0,
            anti_alias: [0.0; 2],
            dc: 0.0,
        }
    }

    pub(super) fn set_drive(&mut self, drive: f32) {
        self.target_drive = drive;
    }

    pub(super) fn sample(&mut self, input: f32) -> f32 {
        self.parameters.drive += (self.target_drive - self.parameters.drive) * self.smoothing;

        let p = self.parameters;

        if !p.enabled {
            return input;
        }

        // Exponential one-pole coefficient from a cutoff in Hz.
        let alpha = |hz: f32| 1.0 - (-TAU * hz / self.rate).exp();

        // Two low-pass poles preserve an independent clean bass signal.
        // The cutoff spans 150 Hz to 10 kHz on an exponential scale.
        let clean_alpha = alpha(150.0 * (p.clean_pass * 4.199705).exp());

        self.clean[0] += (input - self.clean[0]) * clean_alpha;
        self.clean[1] += (self.clean[0] - self.clean[1]) * clean_alpha;

        // Boost the 120–1800 Hz band before clipping to tighten the dirty low end.
        self.low += (input - self.low) * alpha(120.0);
        self.mid += (input - self.mid) * alpha(1800.0);

        let pre = input * 0.65 + (self.mid - self.low) * 2.0;

        // Squared drive gives finer control at low gain (1–91×).
        // Headroom sets the clip threshold from 0.65 to 1.75.
        let gain = 1.0 + p.drive * p.drive * 90.0;
        let headroom = 0.65 + p.headroom * 1.1;

        // Clip four interpolated subsamples, with a two-pole low-pass at the
        // oversampled rate to reduce aliasing before returning to base rate.
        let anti_alias_alpha =
            1.0 - (-TAU * 7000.0_f32.min(self.rate * 0.3) / (self.rate * 4.0)).exp();

        for step in 1..=4 {
            let upsampled = self.previous + (pre - self.previous) * step as f32 / 4.0;
            let driven = upsampled * gain / headroom;

            let soft = driven / (1.0 + driven.abs());
            let hard = driven.clamp(-1.0, 1.0);

            // Increasing drive blends up to 45% hard clipping into the soft curve.
            let clipped = (soft + (hard - soft) * p.drive * 0.45) * headroom;

            self.anti_alias[0] += (clipped - self.anti_alias[0]) * anti_alias_alpha;
            self.anti_alias[1] += (self.anti_alias[0] - self.anti_alias[1]) * anti_alias_alpha;
        }

        self.previous = pre;

        // Split the dirty signal into complementary bands. Both EQ controls
        // span −18 to +18 dB, leaving the signal transparent at 0.5.
        let dirty = self.anti_alias[1];
        self.dirty_low += (dirty - self.dirty_low) * alpha(180.0);
        self.dirty_upper += (dirty - self.dirty_upper) * alpha(3000.0);

        let low_gain = 10.0_f32.powf((p.low - 0.5) * 36.0 / 20.0);
        let high_gain = 10.0_f32.powf((p.high - 0.5) * 36.0 / 20.0);

        let dirty = dirty
            + self.dirty_low * (low_gain - 1.0)
            + (dirty - self.dirty_upper) * (high_gain - 1.0);

        // Mix independently, leave headroom for the master, and remove DC at 8 Hz.
        let wet = (dirty * p.dirty + self.clean[1] * p.direct) * 0.7;
        self.dc += (wet - self.dc) * alpha(8.0);

        (wet - self.dc).clamp(-0.98, 0.98)
    }
}
