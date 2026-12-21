use bevy::{
    ecs as bevy_ecs,
    picking::{
        events::PointerPress,
        hover::PointerCaptureMap,
        pointer::{PointerButton, PointerId, PointerLocation, PointerMap, PointerPressState},
    },
    prelude::*,
    window::PrimaryWindow,
};
use lacuna_lib::performance::field::{MOODS, anchor};

use crate::{
    performance::{self, FieldState},
    scope,
};

use super::label;

mod lifeform;

const TOP: f32 = 90.0;
// Reserve the three temporary audition rows above the scope.
const AUDITION_HEIGHT: f32 = 140.0;

#[derive(Component)]
struct FieldSurface;

#[derive(Component)]
struct MoodLabel(usize);

#[derive(Resource, Default)]
struct Grab(Option<PointerId>);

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
        let bottom = scope::height(window) + AUDITION_HEIGHT;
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
    app.init_resource::<Grab>().add_systems(
        Update,
        (
            update_grab.before(performance::advance),
            labels,
            lifeform::draw.after(performance::advance),
        ),
    );
}

pub(super) fn spawn(parent: &mut ChildSpawnerCommands, font: &Handle<Font>) {
    // A transparent picking surface sits behind the audition widgets.
    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(TOP),
                bottom: px(AUDITION_HEIGHT + 160.0),
                width: percent(100),
                ..default()
            },
            Pickable::default(),
            FieldSurface,
        ))
        .observe(press);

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
) {
    if event.button != PointerButton::Primary || grab.0.is_some() {
        return;
    }

    let geometry = Geometry::new(&window);
    let cursor = event.pointer.position;
    let near_target = cursor.distance(geometry.point(field.0.target())) < 24.0;
    let near_lifeform =
        cursor.distance(geometry.point(field.0.position())) < (geometry.radius * 0.30).max(24.0);

    if near_target || near_lifeform {
        grab.0 = Some(event.pointer.id);
        captures.capture(event.pointer.id, event.entity, event.hit.clone());
        field.0.drag(geometry.normalized(cursor));
    }
}

fn update_grab(
    window: Single<&Window, With<PrimaryWindow>>,
    pointers: Res<PointerMap>,
    states: Query<(&PointerLocation, &PointerPressState)>,
    mut grab: ResMut<Grab>,
    mut captures: ResMut<PointerCaptureMap>,
    mut field: ResMut<FieldState>,
) {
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
    mut labels: Query<(&MoodLabel, &mut Node)>,
    mut surface: Single<&mut Node, (With<FieldSurface>, Without<MoodLabel>)>,
) {
    let geometry = Geometry::new(&window);
    let bottom = px(geometry.bottom);

    if surface.bottom != bottom {
        surface.bottom = bottom;
    }

    for (mood, mut node) in &mut labels {
        let point = geometry.center + anchor(mood.0) * (geometry.radius + 27.0);
        // The monospaced 12px labels are about seven pixels wide per character.
        node.left = px(point.x - MOODS[mood.0].len() as f32 * 3.5);
        node.top = px(point.y - 8.0);
    }
}
