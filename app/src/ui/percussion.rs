use bevy::{
    ecs as bevy_ecs,
    input_focus::tab_navigation::TabIndex,
    prelude::*,
    ui_widgets::{Activate, Button},
};

use crate::audio::AudioControls;

use super::{INK, MINT, PANEL, label};

#[derive(Component, Clone, Copy)]
enum Action {
    Toggle,
    NewPattern,
    Density(f32),
    Corrosion(f32),
}

#[derive(Component)]
enum ValueLabel {
    Toggle,
    Density,
    Corrosion,
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, refresh);
}

pub(super) fn spawn(parent: &mut ChildSpawnerCommands, font: &Handle<Font>) {
    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|panel| {
            panel.spawn(row()).with_children(|row| {
                button(
                    row,
                    font,
                    "DRUMS OFF",
                    Action::Toggle,
                    Some(ValueLabel::Toggle),
                );
                button(row, font, "NEW PATTERN", Action::NewPattern, None);
            });

            panel.spawn(row()).with_children(|row| {
                button(row, font, "−", Action::Density(-0.1), None);
                row.spawn((label(font, "DENSITY", 10.0, INK), ValueLabel::Density));
                button(row, font, "+", Action::Density(0.1), None);
            });

            panel.spawn(row()).with_children(|row| {
                button(row, font, "−", Action::Corrosion(-0.1), None);
                row.spawn((label(font, "CORROSION", 10.0, INK), ValueLabel::Corrosion));
                button(row, font, "+", Action::Corrosion(0.1), None);
            });
        });
}

fn row() -> impl Bundle {
    (
        Node {
            width: percent(100),
            column_gap: px(6),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        },
        Pickable::IGNORE,
    )
}

fn button(
    parent: &mut ChildSpawnerCommands,
    font: &Handle<Font>,
    title: &str,
    action: Action,
    value: Option<ValueLabel>,
) {
    parent
        .spawn((
            Button,
            action,
            TabIndex(0),
            Node {
                flex_grow: 1.0,
                min_height: px(32),
                min_width: px(40),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(5)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor::all(Color::srgba(0.72, 0.67, 0.78, 0.12)),
        ))
        .observe(activate)
        .with_children(|button| {
            let mut text = button.spawn(label(font, title, 10.0, INK));
            if let Some(value) = value {
                text.insert(value);
            }
        });
}

fn activate(event: On<Activate>, actions: Query<&Action>, controls: Res<AudioControls>) {
    if let Ok(action) = actions.get(event.entity) {
        let controls = &controls.0;

        match *action {
            Action::Toggle => controls.set_percussion_enabled(!controls.percussion_enabled()),
            Action::NewPattern => controls.new_percussion_pattern(),
            Action::Density(delta) => {
                controls.set_percussion_density(controls.percussion_density() + delta)
            }
            Action::Corrosion(delta) => {
                controls.set_percussion_corrosion(controls.percussion_corrosion() + delta)
            }
        }
    }
}

fn refresh(
    controls: Res<AudioControls>,
    mut labels: Query<(&ValueLabel, &mut Text, &mut TextColor)>,
) {
    let controls = &controls.0;

    for (value, mut text, mut color) in &mut labels {
        let (title, ink) = match value {
            ValueLabel::Toggle if controls.percussion_enabled() => ("DRUMS ON".to_string(), MINT),
            ValueLabel::Toggle => ("DRUMS OFF".to_string(), INK),
            ValueLabel::Density => (
                format!("DENSITY {:.0}%", controls.percussion_density() * 100.0),
                INK,
            ),
            ValueLabel::Corrosion => (
                format!("CORROSION {:.0}%", controls.percussion_corrosion() * 100.0),
                INK,
            ),
        };

        if text.0 != title {
            text.0 = title;
            color.0 = ink;
        }
    }
}
