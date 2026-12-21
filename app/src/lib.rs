#![cfg(target_arch = "wasm32")]

mod app;
mod audio;
mod performance;
mod scope;
mod ui;

pub use app::start;
