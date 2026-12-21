use lacuna_lib::{
    audio::{Controls, Engine},
    config::Config,
    music::{
        bell::BellMelody,
        clock::ClockFrame,
        harmony::{Harmony, Key, Scale},
    },
    performance::{
        field::{EmotionField, anchor},
        sound::{EmotionSound, SoundTargets},
    },
    voices::bell::Bell,
};

fn config() -> Config {
    Config::parse(include_str!("../../web/config.toml")).unwrap()
}

fn energy(frames: &[[f32; 2]]) -> f64 {
    frames
        .iter()
        .flatten()
        .map(|sample| f64::from(*sample).powi(2))
        .sum()
}

#[test]
fn bell_has_a_soft_onset_stereo_resonance_and_a_decaying_tail() {
    let mut targets = config().bell;
    targets.reverb.mix = 0.0;
    let mut bell = Bell::new(48_000, targets);
    bell.strike(81, 0.8);
    let mut first = Vec::new();
    for _ in 0..48_000 {
        first.push(bell.next_sample());
    }

    assert_eq!(first[0], [0.0; 2]);
    assert!(energy(&first) > 1.0);
    assert!(first.iter().any(|frame| frame[0] != frame[1]));
    assert!(
        first
            .iter()
            .flatten()
            .all(|sample| sample.is_finite() && sample.abs() <= 1.0)
    );

    for _ in 0..48_000 * 10 {
        bell.next_sample();
    }
    let late: Vec<_> = (0..48_000).map(|_| bell.next_sample()).collect();
    assert!(energy(&late) < energy(&first) * 0.001);
}

#[test]
fn extreme_bell_polyphony_and_high_pitches_remain_finite() {
    let mut targets = config().bell;
    targets.parameters.timbre.brightness = 1.0;
    targets.parameters.timbre.hum = 1.0;
    targets.parameters.timbre.decay = 1.0;
    targets.reverb.decay = 1.0;
    let mut bell = Bell::new(8_000, targets);

    for note in 76..=127 {
        bell.strike(note, 1.0);
        for _ in 0..80 {
            assert!(bell.next_sample().into_iter().all(f32::is_finite));
        }
    }

    for _ in 0..16_000 {
        assert!(bell.next_sample().into_iter().all(f32::is_finite));
    }
}

#[test]
fn melody_is_seeded_sparse_and_uses_the_current_scale() {
    let mut parameters = config().music.harmony;
    parameters.pace = 0.0;
    parameters.breath = 1.0;
    let key = Key {
        tonic: 6,
        scale: Scale::Minor,
    };
    let mut harmony = Harmony::new(key, 2, 10, parameters);
    let mut melody = BellMelody::new(42);
    let mut replica = BellMelody::new(42);
    let mut silent = BellMelody::new(42);
    let mut heard = 0;

    for step in 0..128 {
        let clock = ClockFrame {
            step,
            phase: 0.0,
            started: true,
        };
        harmony.tick(clock, parameters, [1.0 / 6.0; 6]);
        let chord = harmony.current();
        let note = melody.tick(clock, chord, harmony.key(), 1.0);
        assert_eq!(note, replica.tick(clock, chord, harmony.key(), 1.0));
        assert!(silent.tick(clock, chord, harmony.key(), 0.0).is_none());
        assert!(
            melody
                .tick(
                    ClockFrame {
                        started: false,
                        ..clock
                    },
                    chord,
                    harmony.key(),
                    1.0
                )
                .is_none()
        );

        if let Some(note) = note {
            assert!((76..=93).contains(&note.pitch));
            assert!(
                (0..7).any(|degree| (key.tonic + key.scale.step(degree)) % 12 == note.pitch % 12)
            );
            if [6, 26, 54].contains(&(step % 64)) {
                assert!(
                    chord
                        .unwrap()
                        .notes()
                        .iter()
                        .any(|pitch| pitch % 12 == note.pitch % 12)
                );
            }
            heard += 1;
        }
    }

    assert_eq!(heard, 10);
}

#[test]
fn bloom_and_dream_bring_out_the_bell() {
    let config = config();
    let mut sound = EmotionSound::new(&config, 42);
    let mut field = EmotionField::new(config.emotions, 42);
    let mut mood = |index| {
        field.drag(anchor(index));
        field.advance(0.0, 100.0);
        sound.arrive(&field);

        sound.advance(&field, 0.0, 100.0)
    };

    let bloom = mood(3);
    let dream = mood(5);
    let panic = mood(2);
    assert!(bloom.bell_activity > 0.75);
    assert!(bloom.gains.bell > dream.gains.bell);
    assert!(dream.bell_activity > 0.2 && dream.bell_activity < bloom.bell_activity);
    assert!(panic.bell_activity < 0.01 && panic.gains.bell < 0.01);
}

#[test]
fn engine_plays_bells_from_harmony_and_respects_master_mute() {
    let config = config();
    let mut targets = SoundTargets::new(&config);
    targets.bell_activity = 1.0;
    let (mut engine, mut output) = Engine::new(8_000, config, 42);
    let controls = Controls::default();
    let mut frames = vec![[0.0; 2]; 8_000 * 3];
    output.publish(targets);
    engine.render(&controls, &mut frames);
    assert_eq!(energy(&frames), 0.0);

    controls.set_bell_enabled(true);
    engine.render(&controls, &mut frames);
    assert!(energy(&frames) > 0.01);
    assert!(
        frames
            .iter()
            .flatten()
            .all(|sample| sample.is_finite() && sample.abs() <= 0.72)
    );

    controls.set_muted(true);
    engine.render(&controls, &mut frames);
    assert!(frames[32..].iter().all(|frame| *frame == [0.0; 2]));
}

#[test]
fn invalid_bell_parameters_are_rejected() {
    let definition = include_str!("../../web/config.toml");
    let invalid = definition.replace("brightness = 0.38", "brightness = 1.5");
    assert!(
        Config::parse(&invalid)
            .unwrap_err()
            .contains("bell.parameters.timbre.brightness")
    );
}
