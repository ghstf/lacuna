use std::f32::consts::{PI, TAU};

use bevy::{prelude::*, window::PrimaryWindow};
use lacuna_lib::performance::field::{EmotionField, anchor, weights};

use crate::{
    audio::AudioControls,
    performance::{FieldState, PerformanceState},
};

use super::Geometry;

pub(super) const COLORS: [[f32; 3]; 6] = [
    [0.56, 0.57, 0.73],
    [0.61, 0.49, 0.65],
    [0.77, 0.56, 0.49],
    [0.70, 0.39, 0.48],
    [0.45, 0.48, 0.54],
    [0.57, 0.70, 0.66],
];

#[derive(Default)]
pub(super) struct Animation {
    amplitude: f32,
    wander: f32,
    morph: f32,
}

pub(super) fn draw(
    window: Single<&Window, With<PrimaryWindow>>,
    controls: Res<AudioControls>,
    field: Res<FieldState>,
    performance: Res<PerformanceState>,
    time: Res<Time>,
    mut animation: Local<Animation>,
    mut gizmos: Gizmos,
) {
    let geometry = Geometry::new(&window);
    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    let peak = controls
        .0
        .trace()
        .iter()
        .flatten()
        .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));

    // Follow the actual output amplitude with a 100 ms time constant.
    animation.amplitude +=
        ((peak * 3.0).clamp(0.0, 1.0) - animation.amplitude) * (1.0 - (-10.0 * dt).exp());
    animation.wander +=
        (f32::from(field.0.wandering()) - animation.wander) * (1.0 - (-4.0 * dt).exp());
    animation.morph = performance.0.morph_strength();

    let weights = weights(field.0.position());
    guides(&mut gizmos, geometry, weights);
    orbit(&mut gizmos, geometry, t, animation.wander);
    rebirth_trail(&mut gizmos, geometry, &field.0);

    let (position, opacity) = field.0.appearance();
    let origin = geometry.point(position);
    let target = geometry.point(field.0.target());
    if field.0.arrival_progress().is_none() {
        gizmos.line_2d(
            geometry.world(origin),
            geometry.world(target),
            Color::srgba(0.73, 0.65, 0.85, 0.30),
        );
    }
    gizmos
        .circle_2d(geometry.world(target), 9.0, super::super::INK)
        .resolution(24);
    gizmos.circle_2d(geometry.world(target), 3.0, super::super::INK);

    let tint: [f32; 3] = std::array::from_fn(|channel| {
        COLORS
            .iter()
            .zip(weights)
            .map(|(rgb, weight)| rgb[channel] * weight)
            .sum()
    });
    contours(&mut gizmos, geometry, origin, tint, t, &animation, opacity);
    if let Some(progress) = field.0.arrival_progress() {
        arrival_glow(&mut gizmos, geometry, origin, tint, progress);
    }
}

fn guides(gizmos: &mut Gizmos, geometry: Geometry, weights: [f32; 6]) {
    let center = geometry.world(geometry.center);

    for ratio in [0.25, 0.5, 0.75, 1.0] {
        gizmos
            .circle_2d(
                center,
                geometry.radius * ratio,
                Color::srgba(0.48, 0.40, 0.57, 0.12 + ratio * 0.14),
            )
            .resolution(128);
    }

    for (index, [r, g, b]) in COLORS.into_iter().enumerate() {
        let point = geometry.world(geometry.point(anchor(index)));
        let strength = weights[index];
        gizmos.line_2d(center, point, Color::srgba(r, g, b, 0.15 + strength * 0.18));
        gizmos.circle_2d(point, 3.0, Color::srgb(r, g, b));
        gizmos
            .circle_2d(
                point,
                5.0 + strength * 4.0,
                Color::srgba(r, g, b, strength * 0.28),
            )
            .resolution(32);
    }
}

fn arrival_glow(
    gizmos: &mut Gizmos,
    geometry: Geometry,
    origin: Vec2,
    tint: [f32; 3],
    progress: f32,
) {
    // Three expanding rings mark the teleport while the lifeform keeps its audio-driven size.
    let glow = (PI * progress).sin();
    for ring in 0..3 {
        let phase = (progress + ring as f32 / 3.0).fract();
        gizmos
            .circle_2d(
                geometry.world(origin),
                geometry.radius * (0.08 + phase * 0.32),
                Color::srgba(tint[0], tint[1], tint[2], glow * (1.0 - phase) * 0.28),
            )
            .resolution(96);
    }
}

fn orbit(gizmos: &mut Gizmos, geometry: Geometry, time: f32, opacity: f32) {
    if opacity < 0.001 {
        return;
    }

    // Two soft opposing trails orbit at 90% of the field radius.
    let radius = geometry.radius * (0.90 + 0.012 * (time * 0.35).sin());
    for (offset, [r, g, b]) in [(0.0, [0.57, 0.78, 0.73]), (PI, [0.76, 0.61, 0.90])] {
        let angle = time * 0.30 + offset;
        for segment in 0..48 {
            let a = segment as f32 / 48.0;
            let b_step = (segment + 1) as f32 / 48.0;
            let point = |progress| {
                geometry.world(
                    geometry.center + Vec2::from_angle(angle - (1.0 - progress) * 1.2) * radius,
                )
            };

            gizmos.line_2d(
                point(a),
                point(b_step),
                Color::srgba(r, g, b, opacity * a * a * 0.50),
            );
        }

        let head = geometry.world(geometry.center + Vec2::from_angle(angle) * radius);
        for (size, alpha) in [(8.0, 0.04), (4.0, 0.13), (1.5, 0.85)] {
            gizmos.circle_2d(head, size, Color::srgba(r, g, b, opacity * alpha));
        }
    }
}

fn rebirth_trail(gizmos: &mut Gizmos, geometry: Geometry, field: &EmotionField) {
    let Some((points, opacity)) = field.rebirth_trail() else {
        return;
    };

    // The violet trail brightens toward the moving lifeform.
    for (index, pair) in points.windows(2).enumerate() {
        let strength = (index + 1) as f32 / (points.len() - 1) as f32;
        gizmos.line_2d(
            geometry.world(geometry.point(pair[0])),
            geometry.world(geometry.point(pair[1])),
            Color::srgba(0.76, 0.61, 0.90, strength.powi(2) * 0.60 * opacity),
        );
    }

    for (index, point) in points.iter().step_by(6).enumerate().take(8) {
        let strength = index as f32 / 8.0;
        gizmos.circle_2d(
            geometry.world(geometry.point(*point)),
            1.5 + 2.5 * strength,
            Color::srgba(0.76, 0.61, 0.90, 0.35 * strength * opacity),
        );
    }
}

fn contours(
    gizmos: &mut Gizmos,
    geometry: Geometry,
    origin: Vec2,
    tint: [f32; 3],
    time: f32,
    animation: &Animation,
    opacity: f32,
) {
    let amplitude = animation.amplitude;
    let morph = animation.morph;
    let size = geometry.radius * (0.18 + 0.10 * amplitude + 0.035 * (time * 1.4).sin());
    let fullness = ((amplitude - 0.005).max(0.0) / 0.995).sqrt();

    // At silence only the outer contours remain; sound fills the center inward.
    for layer in 0..36 {
        let f = (layer + 1) as f32 / 36.0;
        let fill = ((f - (0.92 - fullness * 0.92)) / 0.08).clamp(0.0, 1.0);
        if fill == 0.0 {
            continue;
        }

        let points = (0..=100).map(|i| {
            let angle = TAU * i as f32 / 100.0;
            // Three spatial harmonics give the shell a slowly shifting irregular contour.
            // Audio increases the finer ripples; morph adds independent twisting waves.
            let wave = 1.0
                + 0.15 * (angle * 3.0 + time * 0.7 + f).sin()
                + 0.09 * (angle * 5.0 - time * 1.1).cos()
                + (0.06 + amplitude * 0.12) * (angle * 9.0 + time * 2.4 + f * 2.5).sin()
                + morph
                    * (0.08 * (angle * 2.0 - time * 0.65 + f * 3.0).sin()
                        + 0.045 * (angle * 7.0 + time * 0.9 - f * 2.0).cos());
            let twist = morph * 0.16 * (time * 0.4 + f * TAU).sin();

            geometry.world(origin + Vec2::from_angle(angle + twist) * size * f * wave)
        });

        gizmos.linestrip_2d(
            points,
            Color::srgba(
                0.48 + tint[0] * 0.36 + morph * 0.04 * (time * 0.7 + f * TAU).sin(),
                0.37 + tint[1] * 0.36 + morph * 0.045 * (time * 0.6 - f * TAU).cos(),
                0.61 + tint[2] * 0.36,
                (0.08 + f * 0.27 + morph * 0.04) * fill * opacity,
            ),
        );
    }

    if morph > 0.001 {
        // Three rotating elliptical ribbons make transformations visible on the shell.
        for ribbon in 0..3 {
            let phase = time * 0.55 + ribbon as f32 * TAU / 3.0;
            let turn = Vec2::from_angle(phase * 0.28);
            let points = (0..=96).map(|point| {
                let angle = point as f32 / 96.0 * TAU;
                let surface = Vec2::new(
                    angle.cos() * 0.88,
                    angle.sin() * 0.65 * phase.cos() + (angle * 3.0 + phase).sin() * 0.08,
                );

                geometry.world(origin + surface.rotate(turn) * size)
            });

            gizmos.linestrip_2d(
                points,
                Color::srgba(
                    0.66 + 0.12 * phase.sin(),
                    0.79,
                    0.89,
                    morph * 0.36 * opacity,
                ),
            );
        }
    }
}
