use std::sync::Arc;

// Bevy's derive macros need the alias for a target-specific Bevy dependency.
use bevy::{ecs as bevy_ecs, prelude::Resource};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use lacuna_lib::{
    audio::{BLOCK_SIZE, Controls, Engine, PerformanceControls},
    config::Config,
    performance::sound::SoundTargets,
};

#[derive(Resource)]
pub(super) struct AudioControls(pub(super) Arc<Controls>);

pub(super) struct Playback {
    _stream: cpal::Stream,
}

impl Playback {
    pub fn start(
        controls: Arc<Controls>,
        definition: Config,
        seed: u32,
        initial: SoundTargets,
    ) -> Result<(Self, PerformanceControls), Box<dyn std::error::Error>> {
        let host = cpal::host_from_id(cpal::HostId::AudioWorklet)?;
        let device = host
            .default_output_device()
            .ok_or("No browser audio output")?;

        let config = cpal::StreamConfig {
            channels: 2,
            ..device.default_output_config()?.config()
        };

        let sample_rate = config.sample_rate;
        let (mut engine, mut performance) = Engine::new(sample_rate, definition, seed);
        performance.publish(initial);

        let mut scratch = [[0.0; 2]; BLOCK_SIZE];

        let stream = device.build_output_stream(
            config,
            move |output: &mut [f32], _| {
                for chunk in output.chunks_mut(BLOCK_SIZE * 2) {
                    let mut frames = chunk.chunks_exact_mut(2);
                    let prepared = &mut scratch[..frames.len()];

                    engine.render(&controls, prepared);

                    for (frame, sample) in frames.by_ref().zip(prepared) {
                        frame.copy_from_slice(sample);
                    }

                    frames.into_remainder().fill(0.0);
                }
            },
            |error| bevy::log::error!("Audio stream: {error}"),
            None,
        )?;

        stream.play()?;

        Ok((Self { _stream: stream }, performance))
    }
}
