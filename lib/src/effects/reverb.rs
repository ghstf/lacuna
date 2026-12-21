use std::f32::consts::TAU;

use serde::Deserialize;

use crate::dsp::{delay::Delay, filter::OnePole, smoothing::approach};

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReverbParameters {
    pub mix: f32,
    pub decay: f32,
    pub width: f32,
}

impl ReverbParameters {
    pub(crate) fn continuous(self) -> [(&'static str, f32); 3] {
        [
            ("mix", self.mix),
            ("decay", self.decay),
            ("width", self.width),
        ]
    }
}

/// Long stereo reverb with independent feedback memory per instance.
pub struct Reverb {
    rate: f32,
    diffusion: [Delay; 3],
    tank: [Delay; 4],
    modulation: [Delay; 2],
    low: [OnePole; 4],
    dc: [OnePole; 2],
    phase: f32,
    current: ReverbParameters,
    smoothing: f32,
}

impl Reverb {
    pub fn new(sample_rate: u32, parameters: ReverbParameters) -> Self {
        let rate = sample_rate as f32;
        let delay = |seconds| Delay::new((rate * seconds) as usize);

        Self {
            rate,
            diffusion: [0.0101, 0.0167, 0.0253].map(delay),
            tank: [0.1193, 0.1499, 0.1739, 0.2111].map(delay),
            modulation: [delay(0.014), delay(0.014)],
            low: [OnePole::default(); 4],
            dc: [OnePole::default(); 2],
            phase: 0.0,
            current: parameters,
            smoothing: (85.0 / rate).min(1.0),
        }
    }

    pub fn sample(&mut self, input: [f32; 2], target: ReverbParameters) -> [f32; 2] {
        approach(&mut self.current.mix, target.mix, self.smoothing);
        approach(&mut self.current.decay, target.decay, self.smoothing);
        approach(&mut self.current.width, target.width, self.smoothing);
        let p = self.current;

        // Excite the tank from the stereo midpoint; preserve dry stereo information below.
        let mid = (input[0] + input[1]) * 0.5;
        let fresh = self
            .diffusion
            .iter_mut()
            .fold(mid, |value, line| line.diffuse(value));
        let taps = self.tank.each_ref().map(Delay::next);
        let reflection = taps.iter().sum::<f32>() * 0.5;
        let feedback = 0.55 + p.decay * 0.435;

        for (index, line) in self.tank.iter_mut().enumerate() {
            let damped = self.low[index].process(taps[index] - reflection, 0.19);
            let sign = if index.is_multiple_of(2) { 1.0 } else { -1.0 };
            line.push(fresh * sign * 0.32 + damped * feedback);
        }

        let stereo = [
            (taps[0] + taps[1] - taps[2] - taps[3]) * 0.72,
            (taps[0] - taps[1] - taps[2] + taps[3]) * 0.72,
        ];

        // A 0.21 Hz modulation shifts the two returns in opposite directions by up to 1.4 ms.
        self.phase = (self.phase + 0.21 / self.rate).fract();
        let wet: [f32; 2] = std::array::from_fn(|channel| {
            let detune = self.rate * 0.0014 * (TAU * (self.phase + channel as f32 * 0.5)).sin();
            let line = &mut self.modulation[channel];
            let sample = line.tap(self.rate * 0.004 + detune);
            line.push(stereo[channel]);
            let dc = self.dc[channel].process(sample, (40.0 / self.rate).min(1.0));

            sample - dc
        });
        let wet_mid = (wet[0] + wet[1]) * 0.5;

        std::array::from_fn(|channel| {
            let widened = wet_mid + (wet[channel] - wet_mid) * p.width;

            input[channel] * (1.0 - p.mix) + widened * p.mix
        })
    }
}
