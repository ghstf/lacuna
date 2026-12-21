use serde::Deserialize;

use crate::dsp::{
    filter::{OnePole, low_pass_coefficient},
    smoothing::{approach, sample_coefficient},
};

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
    clean: [OnePole; 2],
    low: OnePole,
    mid: OnePole,
    dirty_low: OnePole,
    dirty_upper: OnePole,
    previous: f32,
    anti_alias: [OnePole; 2],
    dc: OnePole,
}

impl Distortion {
    pub(super) fn new(sample_rate: u32, parameters: DistortionParameters) -> Self {
        Self {
            rate: sample_rate as f32,
            parameters,
            target_drive: parameters.drive,
            // The original distortion smooths controls over a 12 ms time constant.
            smoothing: sample_coefficient(sample_rate as f32, 0.012),
            clean: [OnePole::default(); 2],
            low: OnePole::default(),
            mid: OnePole::default(),
            dirty_low: OnePole::default(),
            dirty_upper: OnePole::default(),
            previous: 0.0,
            anti_alias: [OnePole::default(); 2],
            dc: OnePole::default(),
        }
    }

    pub(super) fn set_drive(&mut self, drive: f32) {
        self.target_drive = drive;
    }

    pub(super) fn sample(&mut self, input: f32) -> f32 {
        approach(
            &mut self.parameters.drive,
            self.target_drive,
            self.smoothing,
        );

        let p = self.parameters;

        if !p.enabled {
            return input;
        }

        // Exponential one-pole coefficient from a cutoff in Hz.
        let alpha = |hz: f32| low_pass_coefficient(self.rate, hz);

        // Two low-pass poles preserve an independent clean bass signal.
        // The cutoff spans 150 Hz to 10 kHz on an exponential scale.
        let clean_alpha = alpha(150.0 * (p.clean_pass * 4.199705).exp());

        let clean = self.clean[0].process(input, clean_alpha);
        let clean = self.clean[1].process(clean, clean_alpha);

        // Boost the 120–1800 Hz band before clipping to tighten the dirty low end.
        let low = self.low.process(input, alpha(120.0));
        let mid = self.mid.process(input, alpha(1800.0));

        let pre = input * 0.65 + (mid - low) * 2.0;

        // Squared drive gives finer control at low gain (1–91×).
        // Headroom sets the clip threshold from 0.65 to 1.75.
        let gain = 1.0 + p.drive * p.drive * 90.0;
        let headroom = 0.65 + p.headroom * 1.1;

        // Clip four interpolated subsamples, with a two-pole low-pass at the
        // oversampled rate to reduce aliasing before returning to base rate.
        let anti_alias_alpha =
            low_pass_coefficient(self.rate * 4.0, 7000.0_f32.min(self.rate * 0.3));

        for step in 1..=4 {
            let upsampled = self.previous + (pre - self.previous) * step as f32 / 4.0;
            let driven = upsampled * gain / headroom;

            let soft = driven / (1.0 + driven.abs());
            let hard = driven.clamp(-1.0, 1.0);

            // Increasing drive blends up to 45% hard clipping into the soft curve.
            let clipped = (soft + (hard - soft) * p.drive * 0.45) * headroom;

            let filtered = self.anti_alias[0].process(clipped, anti_alias_alpha);
            self.anti_alias[1].process(filtered, anti_alias_alpha);
        }

        self.previous = pre;

        // Split the dirty signal into complementary bands. Both EQ controls
        // span −18 to +18 dB, leaving the signal transparent at 0.5.
        let dirty = self.anti_alias[1].value();
        let dirty_low = self.dirty_low.process(dirty, alpha(180.0));
        let dirty_upper = self.dirty_upper.process(dirty, alpha(3000.0));

        let low_gain = 10.0_f32.powf((p.low - 0.5) * 36.0 / 20.0);
        let high_gain = 10.0_f32.powf((p.high - 0.5) * 36.0 / 20.0);

        let dirty =
            dirty + dirty_low * (low_gain - 1.0) + (dirty - dirty_upper) * (high_gain - 1.0);

        // Mix independently, leave headroom for the master, and remove DC at 8 Hz.
        let wet = (dirty * p.dirty + clean * p.direct) * 0.7;
        let dc = self.dc.process(wet, alpha(8.0));

        (wet - dc).clamp(-0.98, 0.98)
    }
}
