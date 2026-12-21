use bevy::{
    input_focus::tab_navigation::{TabGroup, TabNavigationPlugin},
    prelude::*,
    window::{CursorIcon, CustomCursor, CustomCursorImage, PrimaryWindow},
};

mod audition;
mod families;
mod field;
mod master;
mod percussion;

const INK: Color = Color::srgb(0.72, 0.67, 0.78);
const MINT: Color = Color::srgb(0.76, 0.86, 0.83);
const PANEL: Color = Color::srgba(0.035, 0.03, 0.05, 0.38);

pub(super) fn plugin(app: &mut App) {
    app.add_plugins((
        TabNavigationPlugin,
        master::plugin,
        audition::plugin,
        families::plugin,
        field::plugin,
        percussion::plugin,
    ))
    .add_systems(Startup, setup);
}

fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    window: Single<Entity, With<PrimaryWindow>>,
) {
    let font = assets.load("fonts/LiberationMono-Regular.ttf");

    commands
        .entity(*window)
        .insert(CursorIcon::Custom(CustomCursor::Image(CustomCursorImage {
            handle: assets.load("cursor.png"),
            hotspot: (16, 16),
            ..default()
        })));

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            Pickable::IGNORE,
            TabGroup::default(),
        ))
        .with_children(|root| {
            field::spawn(root, &font);
            master::spawn(root, &font);
            audition::spawn(root, &font);
        });
}

fn label(font: &Handle<Font>, value: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(value),
        TextFont {
            font: font.clone().into(),
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        Pickable::IGNORE,
    )
}
