use bevy::prelude::*;

use crate::audio::AudioControls;

pub(super) fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);
}

pub(super) fn draw(
    controls: Res<AudioControls>,
    window: Single<&Window>,
    time: Res<Time>,
    mut gain: Local<f32>,
    mut gizmos: Gizmos,
) {
    let trace = controls.0.trace();
    let peak = trace
        .iter()
        .flatten()
        .fold(0.03_f32, |peak, sample| peak.max(sample.abs()));

    *gain += (0.85 / peak - *gain) * (1.0 - (-5.0 * time.delta_secs()).exp());

    let width = window.width();
    let height = 160.0_f32.min(window.height());
    let center = (height - window.height()) * 0.5;
    let colors = [
        Color::srgba(0.72, 0.62, 0.81, 0.95),
        Color::srgba(0.62, 0.53, 0.70, 0.48),
    ];

    for (channel, color) in colors.into_iter().enumerate() {
        gizmos.linestrip_2d(
            trace.iter().step_by(4).enumerate().map(|(index, frame)| {
                Vec2::new(
                    width * (index as f32 / 63.0 - 0.5),
                    center + frame[channel] * *gain * height * 0.42,
                )
            }),
            color,
        );
    }
}
