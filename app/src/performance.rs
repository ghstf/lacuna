use bevy::{ecs as bevy_ecs, prelude::*};
use lacuna_lib::{audio::TimbreControls, performance::BassPerformance};

use crate::audio::AudioControls;

#[derive(Resource)]
pub(super) struct PerformanceState(pub(super) BassPerformance);

#[derive(Resource)]
pub(super) struct TimbreOutput(pub(super) TimbreControls);

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, advance);
}

fn advance(
    controls: Res<AudioControls>,
    mut previous_bars: Local<f64>,
    mut output: ResMut<TimbreOutput>,
    mut performance: ResMut<PerformanceState>,
) {
    let bars = controls.0.bars();
    let elapsed = (bars - *previous_bars) as f32;
    *previous_bars = bars;

    if performance.0.is_transitioning() {
        performance.0.advance(elapsed);
        output.0.set_bass_timbre(performance.0.current());
    }
}
