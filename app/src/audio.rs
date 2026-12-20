use std::sync::Arc;

// Bevy's derive macros need the alias for a target-specific Bevy dependency.
use bevy::{ecs as bevy_ecs, prelude::Resource};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use lacuna_lib::audio::{Controls, Heartbeat};

#[derive(Resource)]
pub(super) struct AudioControls(pub(super) Arc<Controls>);

pub(super) struct Playback {
    _stream: cpal::Stream,
}

impl Playback {
    pub fn start(controls: Arc<Controls>) -> Result<Self, Box<dyn std::error::Error>> {
        let host = cpal::host_from_id(cpal::HostId::AudioWorklet)?;
        let device = host
            .default_output_device()
            .ok_or("No browser audio output")?;
        let config = cpal::StreamConfig {
            channels: 2,
            ..device.default_output_config()?.config()
        };
        let sample_rate = config.sample_rate;
        let mut engine = Heartbeat::new(sample_rate);
        let stream = device.build_output_stream(
            config,
            move |output: &mut [f32], _| {
                let mut frames = output.chunks_exact_mut(2);
                for frame in &mut frames {
                    frame.copy_from_slice(&engine.next_frame(&controls));
                }
                frames.into_remainder().fill(0.0);
            },
            |error| bevy::log::error!("Audio stream: {error}"),
            None,
        )?;

        stream.play()?;

        Ok(Self { _stream: stream })
    }
}
