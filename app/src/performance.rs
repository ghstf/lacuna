use bevy::{ecs as bevy_ecs, prelude::*};
use lacuna_lib::{
    audio::PerformanceControls,
    config::Config,
    performance::{
        field::EmotionField,
        identity::Identity,
        sound::{EmotionSound, SoundTargets},
    },
};

use crate::audio::AudioControls;

#[derive(Resource)]
pub(super) struct PerformanceState(pub(super) Identity);

#[derive(Resource)]
pub(super) struct FieldState(pub(super) EmotionField);

#[derive(Resource)]
pub(super) struct SoundState {
    sound: EmotionSound,
    baseline: SoundTargets,
    seconds_per_bar: f32,
    transition_bars: f32,
    opening: f32,
}

impl SoundState {
    pub(super) fn new(config: &Config, seed: u32) -> Self {
        Self {
            sound: EmotionSound::new(config, seed),
            baseline: SoundTargets::new(config),
            seconds_per_bar: 240.0 / config.music.tempo,
            transition_bars: config.bass.transition_bars,
            opening: 0.0,
        }
    }

    pub(super) fn initial(&mut self, field: &EmotionField) -> SoundTargets {
        self.baseline = self.sound.advance(field, 0.0, 0.0);

        self.baseline
    }

    pub(super) fn morph(&self, identity: &mut Identity) {
        identity.morph(&self.baseline);
    }

    pub(super) fn rebirth(
        &mut self,
        identity: &mut Identity,
        field: &mut EmotionField,
        controls: &AudioControls,
        output: &mut SoundOutput,
    ) {
        if controls.0.playing() {
            field.rebirth(self.transition_bars);
        } else {
            field.opening();
            self.sound.arrive(field);
            self.baseline = self.sound.advance(field, 0.0, 0.0);
            self.opening = 0.0;
        }

        identity.rebirth(&self.baseline);
        controls.0.new_percussion_pattern();
        let mut targets = identity.advance(self.baseline, 0.0);
        self.apply_opening(&mut targets);
        output.0.publish(targets);
        controls.0.set_muted(false);
        controls.0.set_playing(true);
    }

    fn apply_opening(&self, targets: &mut SoundTargets) {
        // Ease the ensemble into its first four bars.
        let t = (self.opening / 4.0).min(1.0);
        let gain = t * t * (3.0 - 2.0 * t);
        targets.gains.bass *= gain;
        targets.gains.percussion *= gain;
        targets.gains.pad *= gain;
        targets.gains.strings *= gain;
        targets.gains.noise *= gain;
        targets.gains.bell *= gain;
    }
}

#[derive(Resource)]
pub(super) struct SoundOutput(pub(super) PerformanceControls);

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, advance);
}

pub(super) fn advance(
    controls: Res<AudioControls>,
    mut previous_bars: Local<f64>,
    mut output: ResMut<SoundOutput>,
    mut performance: ResMut<PerformanceState>,
    mut field: ResMut<FieldState>,
    mut sound: ResMut<SoundState>,
) {
    let bars = controls.0.bars();
    let elapsed = (bars - *previous_bars) as f32;
    *previous_bars = bars;

    let seconds = elapsed * sound.seconds_per_bar;
    field.0.advance(elapsed, seconds);
    sound.baseline = sound.sound.advance(&field.0, elapsed, seconds);
    let mut targets = performance.0.advance(sound.baseline, elapsed);
    sound.opening += elapsed;
    sound.apply_opening(&mut targets);

    output.0.publish(targets);
}
