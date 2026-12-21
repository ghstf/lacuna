use bevy::{ecs as bevy_ecs, prelude::*, window::PrimaryWindow};

use crate::scope;

use super::{INK, label};

pub(super) const HEIGHT: f32 = 78.0;

#[derive(Component)]
struct Instructions;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, position);
}

pub(super) fn spawn(parent: &mut ChildSpawnerCommands, font: &Handle<Font>) {
    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                bottom: px(160.0),
                height: px(HEIGHT),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(4),
                ..default()
            },
            Instructions,
            Pickable::IGNORE,
        ))
        .with_children(|guide| {
            for instruction in [
                "Swipe vertically for rebirth",
                "Swipe horizontally to morph",
                "Drag the lifeform to explore emotions",
            ] {
                guide.spawn(label(font, instruction, 14.0, INK));
            }
        });
}

fn position(
    window: Single<&Window, With<PrimaryWindow>>,
    mut instructions: Single<&mut Node, With<Instructions>>,
) {
    let bottom = px(scope::height(&window));

    if instructions.bottom != bottom {
        instructions.bottom = bottom;
    }
}
