use std::collections::HashMap;

use bevy::{
    ecs as bevy_ecs,
    input_focus::{InputFocus, tab_navigation::TabIndex},
    picking::{
        events::PointerPress,
        hover::{Hovered, PointerCaptureMap},
        pointer::{PointerButton, PointerId, PointerMap, PointerPressState},
    },
    prelude::*,
    ui_widgets::Button,
    window::PrimaryWindow,
};

use crate::{audio::AudioControls, scope};

use super::{INK, MINT, PANEL, families, label, percussion};

const NOTES: [(u8, &str, KeyCode, &str); 8] = [
    (24, "C1", KeyCode::KeyA, "A"),
    (26, "D1", KeyCode::KeyS, "S"),
    (28, "E1", KeyCode::KeyD, "D"),
    (29, "F1", KeyCode::KeyF, "F"),
    (31, "G1", KeyCode::KeyG, "G"),
    (33, "A1", KeyCode::KeyH, "H"),
    (35, "B1", KeyCode::KeyJ, "J"),
    (36, "C2", KeyCode::KeyK, "K"),
];

#[derive(Component)]
struct AuditionPanel;

#[derive(Component)]
struct AuditionNote {
    pitch: u8,
    key: KeyCode,
    held: bool,
}

#[derive(Resource, Default)]
struct HeldPointers(HashMap<PointerId, u8>);

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<HeldPointers>()
        .add_systems(Update, (update, layout));
}

pub(super) fn spawn(parent: &mut ChildSpawnerCommands, font: &Handle<Font>) {
    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(16),
                right: px(16),
                bottom: px(164),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            Pickable::IGNORE,
            GlobalZIndex(40),
            AuditionPanel,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: percent(100),
                    max_width: px(440),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(6),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|group| {
                families::spawn(group, font);
                percussion::spawn(group, font);

                group
                    .spawn((
                        Node {
                            width: percent(100),
                            column_gap: px(6),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|row| {
                        for (pitch, title, key, key_label) in NOTES {
                            row.spawn((
                                Button,
                                Hovered::default(),
                                TabIndex(0),
                                AuditionNote {
                                    pitch,
                                    key,
                                    held: false,
                                },
                                Node {
                                    flex_grow: 1.0,
                                    flex_basis: px(0),
                                    min_width: px(0),
                                    min_height: px(48),
                                    border: UiRect::all(px(1)),
                                    border_radius: BorderRadius::all(px(5)),
                                    flex_direction: FlexDirection::Column,
                                    align_items: AlignItems::Center,
                                    justify_content: JustifyContent::Center,
                                    row_gap: px(4),
                                    ..default()
                                },
                                BackgroundColor(PANEL),
                                BorderColor::all(Color::srgba(0.72, 0.67, 0.78, 0.12)),
                            ))
                            .observe(press_note)
                            .with_children(|button| {
                                button.spawn(label(font, title, 12.0, INK));
                                button.spawn(label(
                                    font,
                                    key_label,
                                    9.0,
                                    Color::srgb(0.57, 0.53, 0.62),
                                ));
                            });
                        }
                    });
            });
        });
}

fn layout(
    window: Single<&Window, With<PrimaryWindow>>,
    mut panel: Single<&mut Node, With<AuditionPanel>>,
) {
    let bottom = px(scope::height(&window) + 4.0);

    if panel.bottom != bottom {
        panel.bottom = bottom;
    }
}

fn press_note(
    mut event: On<PointerPress>,
    notes: Query<&AuditionNote>,
    mut held: ResMut<HeldPointers>,
    mut captures: ResMut<PointerCaptureMap>,
) {
    if event.button != PointerButton::Primary {
        return;
    }

    if let Ok(note) = notes.get(event.entity) {
        event.propagate(false);
        held.0.insert(event.pointer.id, note.pitch);
        captures.capture(event.pointer.id, event.entity, event.hit.clone());
    }
}

fn update(
    controls: Res<AudioControls>,
    keyboard: Res<ButtonInput<KeyCode>>,
    focus: Res<InputFocus>,
    window: Single<&Window, With<PrimaryWindow>>,
    pointers: Res<PointerMap>,
    press_states: Query<&PointerPressState>,
    mut captures: ResMut<PointerCaptureMap>,
    mut held: ResMut<HeldPointers>,
    mut focused_keys: Local<[Option<Entity>; 2]>,
    mut buttons: Query<(
        Entity,
        &mut AuditionNote,
        &Hovered,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
) {
    // Check the underlying pointer state so release outside a button, cancel,
    // and removal of a touch pointer all release its note.
    held.0.retain(|pointer, _| {
        let pressed = window.focused
            && pointers
                .get_entity(*pointer)
                .and_then(|entity| press_states.get(entity).ok())
                .is_some_and(PointerPressState::is_primary_pressed);

        if !pressed {
            captures.release(*pointer);
        }

        pressed
    });

    for (index, key) in [KeyCode::Space, KeyCode::Enter].into_iter().enumerate() {
        if !window.focused || !keyboard.pressed(key) {
            focused_keys[index] = None;
        } else if keyboard.just_pressed(key) {
            focused_keys[index] = focus.get();
        }
    }

    let modifiers = keyboard.any_pressed([
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
        KeyCode::AltLeft,
        KeyCode::AltRight,
        KeyCode::SuperLeft,
        KeyCode::SuperRight,
    ]);

    for (entity, mut note, hovered, mut background, mut border) in &mut buttons {
        let active = window.focused
            && (held.0.values().any(|pitch| *pitch == note.pitch)
                || (!modifiers && keyboard.pressed(note.key))
                || focused_keys.contains(&Some(entity)));

        if note.held != active {
            note.held = active;
            controls.0.set_note(note.pitch, active);
        }

        background.0 = if active {
            Color::srgba(0.68, 0.82, 0.78, 0.12)
        } else {
            PANEL
        };

        *border = BorderColor::all(if active {
            MINT
        } else if hovered.0 || focus.get() == Some(entity) {
            Color::srgba(0.72, 0.67, 0.78, 0.45)
        } else {
            Color::srgba(0.72, 0.67, 0.78, 0.12)
        });
    }
}
