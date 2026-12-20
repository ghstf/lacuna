#![cfg(target_arch = "wasm32")]

mod app;
mod audio;
mod scope;

pub use app::{set_muted, set_volume, start};
