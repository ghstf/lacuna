use bevy::{
    ecs as bevy_ecs,
    input_focus::tab_navigation::TabIndex,
    prelude::*,
    ui_widgets::{
        Activate, Button, Slider, SliderRange, SliderStep, SliderThumb, SliderValue, TrackClick,
        slider_self_update,
    },
};

use crate::audio::AudioControls;

use super::{INK, MINT, PANEL, label};

#[derive(Component)]
struct VolumeSlider;

#[derive(Component)]
struct VolumeFill;

#[derive(Component)]
struct VolumeValue;

#[derive(Component)]
struct MuteLabel;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, (volume, mute));
}

pub(super) fn spawn(parent: &mut ChildSpawnerCommands, font: &Handle<Font>) {
    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                top: px(26),
                min_height: px(44),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            Pickable::IGNORE,
            GlobalZIndex(50),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    padding: UiRect::axes(px(18), px(5)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::MAX,
                    column_gap: px(16),
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(PANEL),
                BorderColor::all(Color::srgba(0.72, 0.67, 0.78, 0.08)),
            ))
            .with_children(|panel| {
                panel
                    .spawn(Node {
                        align_items: AlignItems::Center,
                        column_gap: px(10),
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn(label(font, "VOLUME", 9.0, INK));
                        slider(row);
                        row.spawn((
                            Node {
                                width: px(30),
                                ..default()
                            },
                            label(font, "50%", 9.0, INK),
                            VolumeValue,
                        ));
                    });

                panel.spawn((
                    Node {
                        width: px(1),
                        height: px(14),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.72, 0.67, 0.78, 0.12)),
                    Pickable::IGNORE,
                ));

                panel
                    .spawn((
                        Button,
                        TabIndex(0),
                        Node {
                            min_width: px(36),
                            min_height: px(28),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                    ))
                    .observe(toggle_mute)
                    .with_child((label(font, "MUTE", 9.0, INK), MuteLabel));
            });
        });
}

fn slider(parent: &mut ChildSpawnerCommands) {
    parent
        .spawn((
            Node {
                width: px(86),
                height: px(28),
                ..default()
            },
            Slider {
                track_click: TrackClick::Snap,
                ..default()
            },
            SliderRange::new(0.0, 1.0),
            SliderValue(0.5),
            SliderStep(0.01),
            TabIndex(0),
            VolumeSlider,
        ))
        .observe(slider_self_update)
        .with_children(|slider| {
            slider
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(3),
                        right: px(3),
                        top: px(13),
                        height: px(2),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.72, 0.67, 0.78, 0.15)),
                    Pickable::IGNORE,
                ))
                .with_child((
                    Node {
                        width: percent(50),
                        height: percent(100),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.68, 0.82, 0.78, 0.65)),
                    Pickable::IGNORE,
                    VolumeFill,
                ));

            // Reserve the thumb width so its center stays within the visible rail.
            slider
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(0),
                        right: px(6),
                        top: px(0),
                        bottom: px(0),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_child((
                    Node {
                        position_type: PositionType::Absolute,
                        left: percent(50),
                        top: px(11),
                        width: px(6),
                        height: px(6),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(MINT),
                    SliderThumb,
                    Pickable::IGNORE,
                ));
        });
}

fn volume(
    controls: Res<AudioControls>,
    slider: Query<&SliderValue, (With<VolumeSlider>, Changed<SliderValue>)>,
    mut fill: Query<&mut Node, (With<VolumeFill>, Without<SliderThumb>)>,
    mut thumb: Query<&mut Node, (With<SliderThumb>, Without<VolumeFill>)>,
    mut text: Single<&mut Text, With<VolumeValue>>,
) {
    let Ok(value) = slider.single() else {
        return;
    };

    controls.0.set_volume(value.0);
    let percent_value = value.0 * 100.0;

    if let Ok(mut fill) = fill.single_mut() {
        fill.width = percent(percent_value);
    }

    if let Ok(mut thumb) = thumb.single_mut() {
        thumb.left = percent(percent_value);
    }

    text.0 = format!("{percent_value:.0}%");
}

fn toggle_mute(_: On<Activate>, controls: Res<AudioControls>) {
    controls.0.set_muted(!controls.0.muted());
}

fn mute(
    controls: Res<AudioControls>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mut label: Single<(&mut Text, &mut TextColor), With<MuteLabel>>,
) {
    if keyboard.just_pressed(KeyCode::Escape) {
        controls.0.set_muted(true);
    }

    let (text, color) = &mut *label;
    let muted = controls.0.muted();
    let value = if muted { "UNMUTE" } else { "MUTE" };

    if text.0 != value {
        text.0 = value.into();
        color.0 = if muted { MINT } else { INK };
    }
}
