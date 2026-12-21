use serde::Deserialize;

use crate::dsp::{
    delay::Delay,
    filter::{OnePole, low_pass_coefficient},
    smoothing::{approach, sample_coefficient},
};

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DistortionTimbre {
    pub feedback: f32,
    pub drive: f32,
    pub tone: f32,
}

impl DistortionTimbre {
    pub(crate) fn continuous(self) -> [(&'static str, f32); 3] {
        [
            ("feedback", self.feedback),
            ("drive", self.drive),
            ("tone", self.tone),
        ]
    }

    pub(crate) fn interpolate(self, target: Self, amount: f32) -> Self {
        let lerp = |from: f32, to: f32| from + (to - from) * amount;

        Self {
            feedback: lerp(self.feedback, target.feedback),
            drive: lerp(self.drive, target.drive),
            tone: lerp(self.tone, target.tone),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DistortionParameters {
    pub timbre: DistortionTimbre,
    pub enabled: bool,
}

pub(super) struct Distortion {
    rate: f32,
    delay: Delay,
    current: DistortionTimbre,
    blend: f32,
    smoothing: f32,
    low: OnePole,
    bright: OnePole,
    dc: OnePole,
    amp: Amplifier,
}

impl Distortion {
    pub(super) fn new(rate: f32, parameters: DistortionParameters) -> Self {
        Self {
            rate,
            delay: Delay::new((rate * 0.01) as usize + 4),
            current: parameters.timbre,
            blend: f32::from(parameters.enabled),
            smoothing: sample_coefficient(rate, 0.012),
            low: OnePole::default(),
            bright: OnePole::default(),
            dc: OnePole::default(),
            amp: Amplifier::new(rate),
        }
    }

    pub(super) fn sample(&mut self, input: f32, target: DistortionParameters) -> f32 {
        self.current = self.current.interpolate(target.timbre, self.smoothing);
        approach(&mut self.blend, f32::from(target.enabled), self.smoothing);
        let p = self.current;

        // A short 0.6–2.8 ms feedback delay, with a second offset tap, produces ringing.
        let time = self.rate * (0.0006 + (1.0 - p.feedback) * 0.0022);
        let returning = self.delay.tap(time) * 0.78 + self.delay.tap(time * 1.37) * 0.22;
        let excitation = (input * (1.0 + p.feedback * 4.0)
            + returning * (0.25 + p.feedback * 1.2) * self.blend)
            .tanh();

        // Remove bass from the feedback loop and limit its high-frequency contour.
        let low = self
            .low
            .process(excitation, low_pass_coefficient(self.rate, 600.0));
        let bright = self.bright.process(
            excitation - low,
            low_pass_coefficient(self.rate, 8500.0_f32.min(self.rate * 0.3)),
        );
        self.delay.push(bright * self.blend);

        let wet = self.amp.sample(
            input * (1.0 + p.feedback * 5.0) + returning * p.feedback * 2.0,
            p.drive,
            p.tone,
        );
        let dc = self.dc.process(wet, (30.0 / self.rate).min(1.0));

        input + ((wet - dc).clamp(-0.98, 0.98) - input) * self.blend
    }
}

/// Oversampled guitar-style saturation and cabinet filtering.
struct Amplifier {
    rate: f32,
    low: OnePole,
    mid: OnePole,
    previous: f32,
    cabinet: [OnePole; 2],
    dc: OnePole,
    low_alpha: f32,
    mid_alpha: f32,
    dc_alpha: f32,
}

impl Amplifier {
    fn new(rate: f32) -> Self {
        Self {
            rate,
            low: OnePole::default(),
            mid: OnePole::default(),
            previous: 0.0,
            cabinet: [OnePole::default(); 2],
            dc: OnePole::default(),
            low_alpha: low_pass_coefficient(rate, 65.0),
            mid_alpha: low_pass_coefficient(rate, 1800.0),
            dc_alpha: low_pass_coefficient(rate, 12.0),
        }
    }

    fn sample(&mut self, input: f32, drive: f32, tone: f32) -> f32 {
        let low = self.low.process(input, self.low_alpha);
        let mid = self.mid.process(input, self.mid_alpha);

        // Tighten low frequencies before driving the midrange harder.
        let pre = (input - low) * 0.8 + (mid - low) * 1.2;
        let gain = 1.0 + drive * drive * 48.0;
        let cutoff = (2300.0 + tone * tone * 5200.0).min(self.rate * 0.3);
        let cabinet_alpha = low_pass_coefficient(self.rate * 4.0, cutoff);

        // Interpolate four subsamples through two nonlinear stages. The biased first
        // stage introduces even harmonics; two cabinet poles suppress aliasing and fizz.
        for step in 1..=4 {
            let interpolated = self.previous + (pre - self.previous) * step as f32 * 0.25;
            let bias = 0.1_f32;
            let first = (interpolated * gain + bias).tanh() - bias.tanh();
            let second = (first * (1.0 + drive * 2.5)).tanh();
            let filtered = self.cabinet[0].process(second, cabinet_alpha);
            self.cabinet[1].process(filtered, cabinet_alpha);
        }
        self.previous = pre;

        let wet = self.cabinet[1].value() * 0.52;
        let dc = self.dc.process(wet, self.dc_alpha);

        (wet - dc).clamp(-0.8, 0.8)
    }
}
