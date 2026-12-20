use std::{cell::RefCell, sync::Arc};

use bevy::prelude::*;
use lacuna_lib::audio::Controls;
use wasm_bindgen::prelude::*;

use crate::{
    audio::{AudioControls, Playback},
    scope,
};

thread_local! {
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
}

struct Session {
    controls: Arc<Controls>,
    _stream: Playback,
}

#[wasm_bindgen]
pub fn start() -> Result<(), JsValue> {
    if SESSION.with_borrow(Option::is_some) {
        return Ok(());
    }

    let controls = Arc::new(Controls::default());
    let stream =
        Playback::start(controls.clone()).map_err(|error| JsValue::from_str(&error.to_string()))?;

    SESSION.with_borrow_mut(|session| {
        *session = Some(Session {
            controls: controls.clone(),
            _stream: stream,
        });
    });

    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Lacuna".into(),
                canvas: Some("#lacuna".into()),
                fit_canvas_to_parent: true,
                prevent_default_event_handling: true,
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(Color::srgb(0.025, 0.022, 0.034)))
        .insert_resource(AudioControls(controls))
        .add_systems(Startup, scope::setup)
        .add_systems(Update, scope::draw)
        .run();

    Ok(())
}

#[wasm_bindgen]
pub fn set_volume(volume: f32) {
    SESSION.with_borrow(|session| {
        if let Some(session) = session {
            session.controls.set_volume(volume);
        }
    });
}

#[wasm_bindgen]
pub fn set_muted(muted: bool) {
    SESSION.with_borrow(|session| {
        if let Some(session) = session {
            session.controls.set_muted(muted);
        }
    });
}
