use lacuna_lib::{
    audio::{Controls, Engine},
    config::Config,
    effects::reverb::{Reverb, ReverbParameters},
    music::{
        clock::Clock,
        harmony::{Chord, Harmony, Key, Scale},
        riff::{Riff, RiffParameters},
    },
    notes::NoteMessage,
    performance::{
        field::{EmotionField, anchor},
        sound::EmotionSound,
    },
    voices::strings::{StringTargets, Strings},
};

fn config() -> Config {
    Config::parse(include_str!("../../web/config.toml")).unwrap()
}

fn chord() -> Chord {
    let config = config();
    let key = Key {
        tonic: 0,
        scale: Scale::Minor,
    };
    let mut harmony = Harmony::new(key, 2, 42, config.music.harmony);
    let mut clock = Clock::new(1024, 120.0);

    harmony
        .tick(clock.tick(), config.music.harmony, [1.0 / 6.0; 6])
        .unwrap()
}

fn phrase(
    riff: &mut Riff,
    clock: &mut Clock,
    change: Option<Chord>,
    p: RiffParameters,
) -> Vec<(usize, u8, f32)> {
    let mut notes = Vec::new();

    // At 120 BPM and 1024 Hz, a sixteenth lasts exactly 128 samples.
    for frame in 0..64 * 128 {
        let chord = if frame == 0 { change } else { None };
        let events = riff.tick(clock.tick(), chord, p, true);

        if let Some(NoteMessage::On { note, velocity, .. }) = events[1] {
            notes.push((frame, note, velocity));
        }
    }

    notes
}

#[test]
fn riffs_remember_their_phrase_and_preserve_anchor_timing() {
    let mut p = config().strings.riff;
    p.density = 0.0;
    p.evolve = 0.0;
    let chord = chord();
    let mut riff = Riff::new(42);
    let mut clock = Clock::new(1024, 120.0);
    let sparse = phrase(&mut riff, &mut clock, Some(chord), p);
    assert_eq!(sparse.len(), 2);
    assert_eq!(sparse[0].0, 0);
    assert_eq!(sparse[1].0, 32 * 128);

    p.density = 1.0;
    p.motion = 1.0;
    p.fracture = 1.0;
    let dense = phrase(&mut riff, &mut clock, None, p);
    let repeated = phrase(&mut riff, &mut clock, None, p);
    assert_eq!(dense, repeated);
    assert!(dense.len() > sparse.len());
    assert!(
        dense
            .iter()
            .all(|(_, note, _)| chord.notes().contains(note))
    );
    assert!(dense.iter().any(|(frame, _, _)| frame % 128 != 0));

    p.evolve = 1.0;
    let evolved = phrase(&mut riff, &mut clock, None, p);
    assert_ne!(dense, evolved);

    for anchor in sparse {
        assert!(dense.contains(&anchor));
        assert!(evolved.contains(&anchor));
    }
}

#[test]
fn chord_change_releases_current_string_and_disable_cancels_pending_hits() {
    let mut p = config().strings.riff;
    p.density = 0.0;
    p.gate = 1.0;
    let mut riff = Riff::new(42);
    let mut clock = Clock::new(1024, 120.0);
    let chord = chord();
    let events = riff.tick(clock.tick(), Some(chord), p, true);
    assert!(matches!(events[1], Some(NoteMessage::On { .. })));

    let events = riff.tick(clock.tick(), Some(chord), p, true);
    assert!(matches!(events[0], Some(NoteMessage::Off { .. })));
    assert!(events[1].is_none());

    for _ in 0..128 {
        assert_eq!(riff.tick(clock.tick(), None, p, false), [None; 2]);
    }
}

fn dry_targets() -> StringTargets {
    let mut targets = config().strings.targets();
    targets.distortion.enabled = false;
    targets.drive_reverb.mix = 0.0;
    targets.drive_reverb.drive = 0.0;
    targets.reverb.mix = 0.0;

    targets
}

#[test]
fn waveguide_pluck_is_bounded_and_releases() {
    for rate in [44_100, 48_000] {
        let mut strings = Strings::new(rate, dry_targets(), 42);
        assert_eq!(strings.next_sample(), [0.0; 2]);
        strings.note(NoteMessage::On {
            id: 1,
            note: 60,
            velocity: 0.8,
        });
        let mut peak = 0.0_f32;

        for _ in 0..rate / 4 {
            let [left, right] = strings.next_sample();
            assert_eq!(left, right);
            assert!(left.is_finite());
            peak = peak.max(left.abs());
        }
        assert!(peak > 0.01 && peak < 2.0);

        strings.note(NoteMessage::Off { id: 1 });
        let mut tail = 0.0_f32;
        for frame in 0..rate * 3 {
            let sample = strings.next_sample()[0];
            if frame > rate * 2 {
                tail = tail.max(sample.abs());
            }
        }

        assert!(tail < 0.001);
    }
}

#[test]
fn strum_orders_pitches_and_cancelled_pluck_stays_silent() {
    let mut targets = dry_targets();
    targets.parameters.strum = 1.0;
    let mut strummed = Strings::new(48_000, targets, 42);
    let mut low_only = Strings::new(48_000, targets, 42);
    let low = NoteMessage::On {
        id: 1,
        note: 48,
        velocity: 0.8,
    };
    let high = NoteMessage::On {
        id: 2,
        note: 60,
        velocity: 0.8,
    };

    strummed.notes(&[high, low]);
    low_only.note(low);
    for _ in 0..1000 {
        assert_eq!(strummed.next_sample(), low_only.next_sample());
    }

    strummed.note(NoteMessage::Off { id: 2 });
    for _ in 0..3000 {
        assert_eq!(strummed.next_sample(), low_only.next_sample());
    }
}

#[test]
fn shared_reverb_preserves_dry_stereo_and_instances_are_independent() {
    let dry = ReverbParameters {
        mix: 0.0,
        decay: 0.9,
        width: 1.0,
    };
    let mut reverb = Reverb::new(48_000, dry);
    assert_eq!(reverb.sample([0.2, -0.1], dry), [0.2, -0.1]);

    let wet = ReverbParameters { mix: 1.0, ..dry };
    let mut excited = Reverb::new(48_000, wet);
    let mut silent = Reverb::new(48_000, wet);
    let mut peak = 0.0_f32;
    let mut stereo = false;

    for sample in 0..96_000 {
        let input = if sample < 1000 { [0.2; 2] } else { [0.0; 2] };
        let frame = excited.sample(input, wet);
        assert_eq!(silent.sample([0.0; 2], wet), [0.0; 2]);
        assert!(frame.iter().all(|sample| sample.is_finite()));
        if sample > 4800 {
            peak = peak.max(frame[0].abs());
            stereo |= (frame[0] - frame[1]).abs() > 0.001;
        }
    }

    assert!(peak > 0.01 && stereo);
}

#[test]
fn strings_play_from_harmony_and_follow_emotion_targets() {
    let config = config();
    let mut sound = EmotionSound::new(&config, 42);
    let mut field = EmotionField::new(config.emotions, 43);
    field.drag(anchor(2));
    field.advance(0.0, 120.0);
    let panic = sound.advance(&field, 0.0, 120.0);
    field.drag(anchor(4));
    field.advance(0.0, 120.0);
    let void = sound.advance(&field, 0.0, 120.0);
    assert!(panic.riff.density > void.riff.density + 0.2);
    assert!(panic.strings.distortion.timbre.drive > void.strings.distortion.timbre.drive + 0.3);
    assert!(panic.gains.strings > void.gains.strings);

    let controls = Controls::default();
    controls.set_strings_enabled(true);
    let (mut engine, mut output) = Engine::new(48_000, config, 42);
    output.publish(panic);
    let mut frames = [[0.0; 2]; 4096];
    let mut peak = 0.0_f32;
    let mut stereo = false;

    for _ in 0..24 {
        engine.render(&controls, &mut frames);
        for [left, right] in frames {
            assert!(
                left.is_finite() && right.is_finite() && left.abs() <= 0.72 && right.abs() <= 0.72
            );
            peak = peak.max(left.abs());
            stereo |= (left - right).abs() > 0.001;
        }
    }

    assert!(peak > 0.01 && stereo);
    assert!(controls.bars() > 0.0);

    controls.set_percussion_enabled(true);
    controls.set_pad_enabled(true);
    controls.set_bass_follow_enabled(true);
    for _ in 0..48 {
        engine.render(&controls, &mut frames);
        assert!(
            frames
                .iter()
                .flatten()
                .all(|sample| sample.is_finite() && sample.abs() <= 0.72)
        );
    }
}

#[test]
fn invalid_strings_configuration_reports_full_path() {
    let valid = include_str!("../../web/config.toml");
    assert!(
        Config::parse(&valid.replace("material = 0.6", "material = -0.1"))
            .unwrap_err()
            .contains("strings.parameters.timbre.material")
    );
    assert!(
        Config::parse(&valid.replace("strum = 0.0", "strum = 1.1"))
            .unwrap_err()
            .contains("strings.parameters.strum")
    );
}
