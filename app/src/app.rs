use std::{cell::Cell, sync::Arc};

use bevy::{
    asset::{AssetMetaCheck, AssetPlugin},
    prelude::*,
};
use lacuna_lib::{audio::Controls, config::Config};
use wasm_bindgen::prelude::*;

use crate::{
    audio::{AudioControls, Playback},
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
    let controls = Arc::new(Controls::default());
    let stream = Playback::start(controls.clone(), config)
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
        .insert_non_send(stream)
        .add_plugins(ui::plugin)
        .add_systems(Startup, scope::setup)
        .add_systems(Update, scope::draw)
        .run();

    Ok(())
}
