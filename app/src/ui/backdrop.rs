use bevy::{
    asset as bevy_asset, ecs as bevy_ecs,
    prelude::*,
    reflect as bevy_reflect,
    reflect::TypePath,
    render as bevy_render,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    sprite_render::{Material2d, Material2dPlugin},
    window::PrimaryWindow,
};

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct BackdropMaterial {
    #[uniform(0)]
    viewport: Vec4,
    #[uniform(1)]
    motion: Vec4,
}

impl Material2d for BackdropMaterial {
    fn fragment_shader() -> ShaderRef {
        bevy::asset::AssetPath::from_path(&bevy::asset::embedded_path!("backdrop/atmosphere.wesl"))
            .into_owned()
            .with_source("embedded")
            .into()
    }
}

#[derive(Component)]
struct Backdrop;

#[derive(Default)]
struct Parallax {
    far: Vec2,
    near: Vec2,
}

pub(super) fn plugin(app: &mut App) {
    bevy::asset::embedded_asset!(app, "backdrop/atmosphere.wesl");

    app.add_plugins(Material2dPlugin::<BackdropMaterial>::default())
        .add_systems(Startup, setup)
        .add_systems(Update, update);
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<BackdropMaterial>>,
) {
    commands.spawn((
        Mesh2d(meshes.add(Rectangle::new(1.0, 1.0))),
        MeshMaterial2d(materials.add(BackdropMaterial {
            viewport: Vec4::ONE,
            motion: Vec4::ZERO,
        })),
        Transform::from_xyz(0.0, 0.0, -10.0),
        Backdrop,
        Pickable::IGNORE,
    ));
}

fn update(
    window: Single<&Window, With<PrimaryWindow>>,
    time: Res<Time>,
    mut parallax: Local<Parallax>,
    mut materials: ResMut<Assets<BackdropMaterial>>,
    mut backdrop: Single<(&mut Transform, &MeshMaterial2d<BackdropMaterial>), With<Backdrop>>,
) {
    let size = Vec2::new(window.width().max(1.0), window.height().max(1.0));
    let target = window
        .cursor_position()
        .filter(|_| window.focused)
        .map_or(Vec2::ZERO, |cursor| {
            (cursor / size * 2.0 - Vec2::ONE).clamp(Vec2::NEG_ONE, Vec2::ONE)
        });

    // Far haze and nearby dust follow the pointer at different speeds.
    let dt = time.delta_secs();
    parallax.far = parallax.far.lerp(target, 1.0 - (-dt * 2.0).exp());
    parallax.near = parallax.near.lerp(target, 1.0 - (-dt * 3.5).exp());

    let (transform, handle) = &mut *backdrop;
    transform.scale = size.extend(1.0);

    if let Some(mut material) = materials.get_mut(&handle.0) {
        material.viewport = size.extend(0.0).extend(0.0);
        material.motion = Vec4::new(
            parallax.far.x,
            parallax.far.y,
            parallax.near.x,
            parallax.near.y,
        );
    }
}
