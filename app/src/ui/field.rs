use bevy::{
    ecs as bevy_ecs,
    picking::{
        events::{PointerCancel, PointerPress, PointerRelease},
        hover::PointerCaptureMap,
        pointer::{PointerButton, PointerId, PointerLocation, PointerMap, PointerPressState},
    },
    prelude::*,
    window::PrimaryWindow,
};
use lacuna_lib::performance::{
    field::{MOODS, anchor, weights},
    gesture::{Gesture, recognize},
};

use crate::{
    audio::AudioControls,
    performance::{self, FieldState, PerformanceState, SoundOutput, SoundState},
    scope,
};

use super::{instructions, label};

mod lifeform;

const TOP: f32 = 90.0;

#[derive(Component)]
struct FieldSurface;

#[derive(Component)]
struct MoodLabel(usize);

#[derive(Resource, Default)]
struct Grab(Option<PointerId>);

#[derive(Resource, Default)]
struct Stroke {
    pointer: Option<PointerId>,
    points: Vec<Vec2>,
    fade: f32,
}

#[derive(Clone, Copy)]
struct Geometry {
    center: Vec2,
    radius: f32,
    window: Vec2,
    bottom: f32,
}

impl Geometry {
    fn new(window: &Window) -> Self {
        let size = Vec2::new(window.width(), window.height());
        let bottom = scope::height(window) + instructions::HEIGHT;
        let available = (size.y - TOP - bottom).max(0.0);

        Self {
            center: Vec2::new(size.x * 0.5, TOP + available * 0.5),
            radius: (available * 0.34).min(size.x * 0.28).max(20.0),
            window: size,
            bottom,
        }
    }

    fn point(self, position: Vec2) -> Vec2 {
        self.center + position * self.radius
    }

    fn world(self, position: Vec2) -> Vec2 {
        Vec2::new(
            position.x - self.window.x * 0.5,
            self.window.y * 0.5 - position.y,
        )
    }

    fn normalized(self, position: Vec2) -> Vec2 {
        ((position - self.center) / self.radius).clamp_length_max(1.0)
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Grab>()
        .init_resource::<Stroke>()
        .add_systems(
            Update,
            (
                update_grab.before(performance::advance),
                labels,
                draw_stroke,
                lifeform::draw.after(performance::advance),
            ),
        );
}

pub(super) fn spawn(parent: &mut ChildSpawnerCommands, font: &Handle<Font>) {
    // A transparent picking surface receives lifeform and target grabs.
    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(TOP),
                bottom: px(160.0 + instructions::HEIGHT),
                width: percent(100),
                ..default()
            },
            Pickable::default(),
            FieldSurface,
        ))
        .observe(press)
        .observe(release)
        .observe(cancel);

    for (index, name) in MOODS.into_iter().enumerate() {
        parent.spawn((
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
            label(font, name.to_uppercase(), 12.0, super::INK),
            MoodLabel(index),
        ));
    }
}

fn press(
    event: On<PointerPress>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut grab: ResMut<Grab>,
    mut field: ResMut<FieldState>,
    mut captures: ResMut<PointerCaptureMap>,
    mut stroke: ResMut<Stroke>,
) {
    if event.button != PointerButton::Primary || grab.0.is_some() || stroke.pointer.is_some() {
        return;
    }

    let geometry = Geometry::new(&window);
    let cursor = event.pointer.position;
    if cursor.y < TOP || cursor.y > geometry.window.y - geometry.bottom {
        return;
    }

    let near_target = cursor.distance(geometry.point(field.0.target())) < 24.0;
    let near_lifeform = cursor.distance(geometry.point(field.0.appearance().0))
        < (geometry.radius * 0.30).max(24.0);

    if near_target || near_lifeform {
        grab.0 = Some(event.pointer.id);
        captures.capture(event.pointer.id, event.entity, event.hit.clone());
        field.0.drag(geometry.normalized(cursor));
    } else {
        stroke.pointer = Some(event.pointer.id);
        stroke.points.clear();
        stroke.points.push(cursor);
        stroke.fade = 2.2;
        captures.capture(event.pointer.id, event.entity, event.hit.clone());
    }
}

fn update_grab(
    window: Single<&Window, With<PrimaryWindow>>,
    pointers: Res<PointerMap>,
    states: Query<(&PointerLocation, &PointerPressState)>,
    mut grab: ResMut<Grab>,
    mut captures: ResMut<PointerCaptureMap>,
    mut field: ResMut<FieldState>,
    mut stroke: ResMut<Stroke>,
) {
    if let Some(pointer) = stroke.pointer {
        if !window.focused {
            stroke.pointer = None;
            stroke.points.clear();
            captures.release(pointer);
        } else if let Some(location) = pointers
            .get_entity(pointer)
            .and_then(|entity| states.get(entity).ok())
            .and_then(|(location, _)| location.location())
        {
            if stroke.points.len() < 4096
                && stroke
                    .points
                    .last()
                    .is_some_and(|point| point.distance(location.position) > 2.0)
            {
                stroke.points.push(location.position);
            }
        }
    }

    let Some(pointer) = grab.0 else {
        return;
    };
    let location = pointers
        .get_entity(pointer)
        .and_then(|entity| states.get(entity).ok())
        .filter(|(_, state)| window.focused && state.is_primary_pressed())
        .and_then(|(location, _)| location.location());

    if let Some(location) = location {
        field
            .0
            .drag(Geometry::new(&window).normalized(location.position));
    } else {
        captures.release(pointer);
        grab.0 = None;
        field.0.release();
    }
}

fn labels(
    window: Single<&Window, With<PrimaryWindow>>,
    mut labels: Query<(&MoodLabel, &mut Node, &mut TextColor)>,
    field: Res<FieldState>,
    mut surface: Single<&mut Node, (With<FieldSurface>, Without<MoodLabel>)>,
) {
    let geometry = Geometry::new(&window);
    let bottom = px(geometry.bottom);

    if surface.bottom != bottom {
        surface.bottom = bottom;
    }

    let weights = weights(field.0.position());
    for (mood, mut node, mut color) in &mut labels {
        let point = geometry.center + anchor(mood.0) * (geometry.radius + 27.0);
        // The monospaced 12px labels are about seven pixels wide per character.
        node.left = px(point.x - MOODS[mood.0].len() as f32 * 3.5);
        node.top = px(point.y - 8.0);

        // Bring the active label toward its mood color while retaining readable contrast.
        let [r, g, b] = lifeform::COLORS[mood.0];
        let strength = weights[mood.0];
        color.0 = Color::srgb(
            0.72 + (r + 0.20 - 0.72) * strength,
            0.67 + (g + 0.20 - 0.67) * strength,
            0.78 + (b + 0.20 - 0.78) * strength,
        );
    }
}

fn release(
    event: On<PointerRelease>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut stroke: ResMut<Stroke>,
    mut field: ResMut<FieldState>,
    mut performance: ResMut<PerformanceState>,
    mut sound: ResMut<SoundState>,
    controls: Res<AudioControls>,
    mut output: ResMut<SoundOutput>,
    mut captures: ResMut<PointerCaptureMap>,
) {
    if stroke.pointer != Some(event.pointer.id) || event.button != PointerButton::Primary {
        return;
    }

    stroke.pointer = None;
    captures.release(event.pointer.id);
    if !window.focused {
        stroke.points.clear();
        return;
    }

    if stroke.points.len() < 4096 {
        stroke.points.push(event.pointer.position);
    }
    match recognize(&stroke.points) {
        Some(Gesture::Morph) => sound.morph(&mut performance.0),
        Some(Gesture::Rebirth) => {
            sound.rebirth(&mut performance.0, &mut field.0, &controls, &mut output)
        }
        None => {}
    }
}

fn cancel(
    event: On<PointerCancel>,
    mut stroke: ResMut<Stroke>,
    mut captures: ResMut<PointerCaptureMap>,
) {
    if stroke.pointer == Some(event.pointer.id) {
        stroke.pointer = None;
        stroke.points.clear();
        captures.release(event.pointer.id);
    }
}

fn draw_stroke(
    window: Single<&Window, With<PrimaryWindow>>,
    time: Res<Time>,
    mut stroke: ResMut<Stroke>,
    mut gizmos: Gizmos,
) {
    if stroke.pointer.is_none() {
        stroke.fade = (stroke.fade - time.delta_secs()).max(0.0);
    }

    let geometry = Geometry::new(&window);
    if stroke.fade > 0.0 {
        gizmos.linestrip_2d(
            stroke.points.iter().map(|point| geometry.world(*point)),
            Color::srgba(0.73, 0.65, 0.85, stroke.fade / 2.2 * 0.65),
        );
    }
}
