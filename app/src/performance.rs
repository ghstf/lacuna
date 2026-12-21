use bevy::{ecs as bevy_ecs, prelude::*};
use lacuna_lib::{audio::TimbreControls, performance::BassPerformance};

#[derive(Resource)]
pub(super) struct PerformanceState(pub(super) BassPerformance);

#[derive(Resource)]
pub(super) struct TimbreOutput(pub(super) TimbreControls);

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, advance);
}

fn advance(
    time: Res<Time>,
    mut output: ResMut<TimbreOutput>,
    mut performance: ResMut<PerformanceState>,
) {
    if performance.0.is_transitioning() {
        performance.0.advance(time.delta_secs());
        output.0.set_bass_timbre(performance.0.current());
    }
}
