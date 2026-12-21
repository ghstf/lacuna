use crate::{
    effects::compressor::{Compressor, CompressorParameters},
    performance::sound::VoiceGains,
};

pub(super) struct InstrumentFrames {
    pub bass: f32,
    pub pad: [f32; 2],
    pub strings: [f32; 2],
    pub noise: [f32; 2],
    pub bell: [f32; 2],
}

/// Applies independent post-voice gains and combines the instrument and drum buses.
pub(super) struct Mixer {
    compressor: Compressor,
    gains: VoiceGains,
    smoothing: f32,
}

impl Mixer {
    pub(super) fn new(sample_rate: u32, parameters: CompressorParameters) -> Self {
        Self {
            compressor: Compressor::new(sample_rate, parameters),
            gains: VoiceGains::UNITY,
            // Roughly 2.3 ms at 48 kHz, preserving the existing rate-scaled response.
            smoothing: (0.009 * 48_000.0 / sample_rate as f32).min(1.0),
        }
    }

    pub(super) fn sample(
        &mut self,
        frames: InstrumentFrames,
        drums: [f32; 2],
        key: f32,
        targets: VoiceGains,
    ) -> [f32; 2] {
        self.gains.approach(targets, self.smoothing);

        let bass = frames.bass * self.gains.bass;
        let instruments = std::array::from_fn(|channel| {
            frames.pad[channel] * self.gains.pad
                + bass
                + frames.strings[channel] * self.gains.strings
                + frames.noise[channel] * self.gains.noise
                + frames.bell[channel] * self.gains.bell
        });
        let drums = drums.map(|sample| sample * self.gains.percussion);
        let key = key * self.gains.percussion;

        self.compressor.sample(instruments, drums, key)
    }
}
