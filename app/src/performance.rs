use bevy::{ecs as bevy_ecs, prelude::*};
use lacuna_lib::{
    audio::PerformanceControls,
    config::Config,
    performance::{
        BassPerformance,
        field::EmotionField,
        sound::{EmotionSound, SoundTargets},
    },
};

use crate::audio::AudioControls;

#[derive(Resource)]
pub(super) struct PerformanceState(pub(super) BassPerformance);

#[derive(Resource)]
pub(super) struct FieldState(pub(super) EmotionField);

#[derive(Resource)]
pub(super) struct SoundState {
    sound: EmotionSound,
    seconds_per_bar: f32,
}

impl SoundState {
    pub(super) fn new(config: &Config, seed: u32) -> Self {
        Self {
            sound: EmotionSound::new(config, seed),
            // Four beats per bar, sixty seconds per minute.
            seconds_per_bar: 240.0 / config.music.tempo,
        }
    }

    pub(super) fn initial(&mut self, field: &EmotionField) -> SoundTargets {
        self.sound.advance(field, 0.0, 0.0)
    }
}

#[derive(Resource)]
pub(super) struct SoundOutput(pub(super) PerformanceControls);

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, advance);
}

pub(super) fn advance(
    controls: Res<AudioControls>,
    mut previous_bars: Local<f64>,
    mut output: ResMut<SoundOutput>,
    mut performance: ResMut<PerformanceState>,
    mut field: ResMut<FieldState>,
    mut sound: ResMut<SoundState>,
) {
    let bars = controls.0.bars();
    let elapsed = (bars - *previous_bars) as f32;
    *previous_bars = bars;

    // Both the journey and timbre ramps follow the audio clock, even while muted.
    let seconds = elapsed * sound.seconds_per_bar;
    field.0.advance(elapsed, seconds);
    let mut targets = sound.sound.advance(&field.0, elapsed, seconds);

    performance.0.set_baseline(targets.bass);
    performance.0.advance(elapsed);
    targets.bass = performance.0.current();

    output.0.publish(targets);
}
