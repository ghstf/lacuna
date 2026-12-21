use crate::dsp::smoothing::approach;

use super::Controls;

pub(super) struct Master {
    sample_rate: f32,
    volume: f32,
    emergency_gain: f32,
    trace_stride: u8,
}

impl Master {
    pub(super) fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate: sample_rate as f32,
            volume: 0.0,
            emergency_gain: 1.0,
            trace_stride: 0,
        }
    }

    pub(super) fn sample(&mut self, controls: &Controls, input: [f32; 2]) -> [f32; 2] {
        // Apply per-sample volume smoothing (roughly 10 ms at 48 kHz).
        approach(&mut self.volume, controls.volume(), 0.002);

        let target = f32::from(!controls.muted());

        // Emergency mute ramps linearly over one millisecond, independent of volume.
        let step = 1000.0 / self.sample_rate;
        self.emergency_gain += (target - self.emergency_gain).clamp(-step, step);

        // Guard non-finite DSP output and retain the 72% master ceiling.
        let frame = input.map(|sample| {
            if sample.is_finite() {
                (sample * self.volume).clamp(-0.72, 0.72) * self.emergency_gain
            } else {
                0.0
            }
        });

        // Decimate by eight for the scope, publishing the final audible output.
        if self.trace_stride == 0 {
            controls.publish(frame);
        }

        self.trace_stride = (self.trace_stride + 1) % 8;

        frame
    }
}
