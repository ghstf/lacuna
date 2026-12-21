use crate::dsp::delay::Delay;

pub(super) struct Reverb {
    diffusion: [Delay; 2],
    tank: [Delay; 4],
    times: [f32; 4],
    low: [f32; 4],
}

impl Reverb {
    pub(super) fn new(rate: f32) -> Self {
        // Four unequal delay times avoid a single repeating echo.
        let times = [0.0713, 0.1031, 0.1379, 0.1733].map(|time| rate * time);

        Self {
            diffusion: [
                Delay::new((rate * 0.0137) as usize),
                Delay::new((rate * 0.0193) as usize),
            ],
            tank: times.map(|time| Delay::new(time as usize + 24)),
            times,
            low: [0.0; 4],
        }
    }

    pub(super) fn sample(
        &mut self,
        input: [f32; 2],
        depth: f32,
        darkness: f32,
        motion: f32,
    ) -> [f32; 2] {
        // Excite the tank from the stereo midpoint at half amplitude.
        let mut excitation = (input[0] + input[1]) * 0.25;

        for line in &mut self.diffusion {
            excitation = line.diffuse(excitation);
        }

        // Modulate by a few samples and damp each return according to darkness.
        let values: [f32; 4] = std::array::from_fn(|i| {
            let value = self.tank[i].tap(self.times[i] + motion * (i as f32 - 1.5) * 4.0);
            self.low[i] += (value - self.low[i]) * (0.45 - darkness * 0.32);

            self.low[i]
        });

        // Reflect the four lines around their half-sum; depth sets feedback.
        let sum = values.iter().sum::<f32>() * 0.5;
        let feedback = 0.72 + depth * 0.265;

        for (i, line) in self.tank.iter_mut().enumerate() {
            line.push((excitation + (sum - values[i]) * feedback).tanh());
        }

        [(values[0] + values[2]) * 0.5, (values[1] + values[3]) * 0.5]
    }
}
