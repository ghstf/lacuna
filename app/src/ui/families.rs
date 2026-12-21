use bevy::{
    ecs as bevy_ecs,
    input_focus::tab_navigation::TabIndex,
    picking::hover::Hovered,
    prelude::*,
    ui_widgets::{Activate, Button},
};
use lacuna_lib::performance::BassFamily;

use crate::performance::PerformanceState;

use super::{INK, MINT, PANEL, label};

#[derive(Component, Clone, Copy)]
enum FamilyAction {
    Select(BassFamily),
    Morph,
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, refresh);
}

pub(super) fn spawn(parent: &mut ChildSpawnerCommands, font: &Handle<Font>) {
    parent
        .spawn((
            Node {
                width: percent(100),
                column_gap: px(6),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            for family in BassFamily::ALL {
                button(row, font, family.name(), FamilyAction::Select(family));
            }

            button(row, font, "Morph", FamilyAction::Morph);
        });
}

fn button(
    parent: &mut ChildSpawnerCommands,
    font: &Handle<Font>,
    title: &str,
    action: FamilyAction,
) {
    parent
        .spawn((
            Button,
            Hovered::default(),
            TabIndex(0),
            action,
            Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                min_width: px(0),
                min_height: px(32),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(5)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor::all(Color::srgba(0.72, 0.67, 0.78, 0.12)),
        ))
        .observe(activate)
        .with_child(label(font, title.to_uppercase(), 10.0, INK));
}

fn activate(
    event: On<Activate>,
    actions: Query<&FamilyAction>,
    mut performance: ResMut<PerformanceState>,
) {
    if let Ok(action) = actions.get(event.entity) {
        match action {
            FamilyAction::Select(family) => performance.0.select(*family),
            FamilyAction::Morph => performance.0.morph(),
        }
    }
}

fn refresh(
    performance: Res<PerformanceState>,
    mut buttons: Query<(
        &FamilyAction,
        &Hovered,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
) {
    for (action, hovered, mut background, mut border) in &mut buttons {
        let selected =
            matches!(action, FamilyAction::Select(family) if *family == performance.0.family());

        background.0 = if selected {
            Color::srgba(0.68, 0.82, 0.78, 0.12)
        } else {
            PANEL
        };

        *border = BorderColor::all(if selected {
            MINT
        } else if hovered.0 {
            Color::srgba(0.72, 0.67, 0.78, 0.45)
        } else {
            Color::srgba(0.72, 0.67, 0.78, 0.12)
        });
    }
}
