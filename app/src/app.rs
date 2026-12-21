use std::{cell::Cell, sync::Arc};

use bevy::{
    asset::{AssetMetaCheck, AssetPlugin},
    prelude::*,
};
use lacuna_lib::{
    audio::Controls,
    config::Config,
    performance::{field::EmotionField, identity::Identity},
};
use wasm_bindgen::prelude::*;

use crate::{
    audio::{AudioControls, Playback},
    performance::{self, FieldState, PerformanceState, SoundOutput, SoundState},
    scope, ui,
};

thread_local! {
    static STARTED: Cell<bool> = const { Cell::new(false) };
}

#[wasm_bindgen]
pub fn start(config: &str) -> Result<(), JsValue> {
    if STARTED.with(Cell::get) {
        return Ok(());
    }

    let config = Config::parse(config)
        .map_err(|error| JsValue::from_str(&format!("config.toml: {error}")))?;

    // Independent streams keep wandering, family exploration and rhythm unrelated.
    let seed = || (js_sys::Math::random() * (f64::from(u32::MAX) + 1.0)) as u32;
    let mut performance = Identity::new(&config, seed());
    let field = EmotionField::new(config.emotions, seed());
    let mut sound = SoundState::new(&config, seed());
    let initial = performance.advance(sound.initial(&field), 0.0);

    let controls = Arc::new(Controls::default());
    controls.set_playing(false);
    controls.set_percussion_enabled(true);
    controls.set_pad_enabled(true);
    controls.set_bass_follow_enabled(true);
    controls.set_strings_enabled(true);
    controls.set_noise_enabled(true);
    controls.set_bell_enabled(true);
    let (stream, output) = Playback::start(controls.clone(), config, seed(), initial)
        .map_err(|error| JsValue::from_str(&error.to_string()))?;

    STARTED.with(|started| started.set(true));

    App::new()
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: ".".into(),
                    meta_check: AssetMetaCheck::Never,
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Lacuna".into(),
                        canvas: Some("#lacuna".into()),
                        fit_canvas_to_parent: true,
                        prevent_default_event_handling: true,
                        ..default()
                    }),
                    ..default()
                }),
        )
        .insert_resource(ClearColor(Color::srgb(0.025, 0.022, 0.034)))
        .insert_resource(AudioControls(controls))
        .insert_resource(PerformanceState(performance))
        .insert_resource(FieldState(field))
        .insert_resource(sound)
        .insert_resource(SoundOutput(output))
        .add_plugins(performance::plugin)
        .insert_non_send(stream)
        .add_plugins(ui::plugin)
        .add_systems(Startup, scope::setup)
        .add_systems(Update, scope::draw)
        .run();

    Ok(())
}
