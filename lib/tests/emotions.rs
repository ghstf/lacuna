use glam::Vec2;
use lacuna_lib::{
    audio::{Controls, Engine},
    config::Config,
    performance::{
        BassFamily, BassPerformance,
        field::{EmotionField, anchor, weights},
        sound::EmotionSound,
    },
};

fn config() -> Config {
    Config::parse(include_str!("../../web/config.toml")).unwrap()
}

#[test]
fn center_blends_evenly_and_each_anchor_dominates() {
    for weight in weights(Vec2::ZERO) {
        assert!((weight - 1.0 / 6.0).abs() < 1e-6);
    }

    for index in 0..6 {
        let weights = weights(anchor(index));
        assert!(weights[index] > 0.999);
        assert!((weights.iter().sum::<f32>() - 1.0).abs() < 1e-6);
    }

    assert!(anchor(0).y < 0.0);
    assert!(anchor(5).y > 0.0 && anchor(4).y < 0.0);
}

#[test]
fn drag_interrupts_wandering_until_twenty_four_bars_after_release() {
    let mut field = EmotionField::new(config().emotions, 42);
    assert!(field.wandering());
    field.advance(4.0, 8.0);
    assert!(field.target().length() > 0.0);

    field.drag(Vec2::new(2.0, 0.0));
    assert_eq!(field.target(), Vec2::X);
    assert!(!field.wandering());
    field.advance(30.0, 60.0);
    assert_eq!(field.target(), Vec2::X);

    field.release();
    field.advance(23.0, 46.0);
    assert_eq!(field.target(), Vec2::X);
    assert!(!field.wandering());
    field.advance(1.0, 2.0);
    assert!(field.wandering());
    assert!((field.target() - Vec2::X).length() < 1e-6);

    field.advance(4.0, 8.0);
    assert!((field.target() - Vec2::X).length() > 0.001);
    assert!(field.target().length() <= 1.00001);
}

#[test]
fn sound_follows_lifeform_and_emotions_change_both_voices() {
    let config = config();
    let mut field = EmotionField::new(config.emotions, 42);
    let mut sound = EmotionSound::new(&config, 43);
    field.drag(anchor(2));
    field.advance(0.0, config.emotions.follow_seconds);
    assert!((field.position().length() - (1.0 - (-1.0_f32).exp())).abs() < 1e-5);

    field.advance(0.0, 100.0);
    let panic = sound.advance(&field, 0.0, 100.0);
    field.drag(anchor(4));
    field.advance(0.0, 100.0);
    let void = sound.advance(&field, 0.0, 100.0);

    assert!(panic.bass.drive > void.bass.drive + 0.2);
    assert!(panic.percussion.corrosion > void.percussion.corrosion + 0.4);
    assert!(panic.gains.percussion > 0.6);
    assert!(void.gains.percussion < 0.001);
    assert!(panic.gains.bass > void.gains.bass);
}

#[test]
fn family_trim_survives_mood_movement_without_accumulating_clamp_error() {
    let config = config();
    let mut bass = BassPerformance::new(&config.bass, 42);
    let baseline = bass.current();
    bass.select(BassFamily::Buzz);
    bass.advance(config.bass.transition_bars);
    let destination = bass.current();

    let mut brighter = baseline;
    brighter.morph = 1.0;
    bass.set_baseline(brighter);
    assert_eq!(bass.current().morph, 1.0);

    bass.set_baseline(baseline);
    assert_eq!(bass.current(), destination);
}

#[test]
fn quiet_emotion_attenuates_drum_output_without_stopping_clock() {
    let config = config();
    let mut field = EmotionField::new(config.emotions, 42);
    let mut sound = EmotionSound::new(&config, 43);
    let controls = Controls::default();
    controls.set_percussion_enabled(true);
    let (mut engine, mut output) = Engine::new(48_000, config, 42);
    let mut frames = [[0.0; 2]; 4096];

    field.drag(anchor(2));
    field.advance(0.0, 100.0);
    output.publish(sound.advance(&field, 0.0, 100.0));
    engine.render(&controls, &mut frames);
    assert!(frames.iter().flatten().any(|sample| sample.abs() > 0.04));

    let before = controls.bars();
    field.drag(anchor(4));
    field.advance(0.0, 100.0);
    output.publish(sound.advance(&field, 0.0, 100.0));
    for _ in 0..12 {
        engine.render(&controls, &mut frames);
    }

    assert!(controls.bars() > before);
    assert!(frames.iter().flatten().all(|sample| sample.abs() < 0.001));
}

#[test]
fn bloom_keeps_strings_at_full_mood_gain_through_its_swell() {
    let config = config();
    let mut field = EmotionField::new(config.emotions, 42);
    let mut sound = EmotionSound::new(&config, 43);
    field.drag(anchor(3));
    field.advance(0.0, 120.0);

    let trough = sound.advance(&field, 0.0, 120.0);
    let crest = sound.advance(&field, 15.0, 120.0);
    let next_trough = sound.advance(&field, 15.0, 120.0);

    assert!((trough.gains.strings - crest.gains.strings).abs() < 1e-5);
    assert!((trough.gains.strings - next_trough.gains.strings).abs() < 1e-5);
    assert!(crest.strings.parameters.timbre.body > trough.strings.parameters.timbre.body);
}
