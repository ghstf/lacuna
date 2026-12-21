use lacuna_lib::{
    audio::{Controls, Engine},
    config::Config,
    music::{
        bass::{BassFollower, bass_pitch},
        clock::ClockFrame,
        harmony::{Harmony, Key, Scale},
    },
    notes::NoteMessage,
    voices::pad::Pad,
};

fn config() -> Config {
    Config::parse(include_str!("../../web/config.toml")).unwrap()
}

fn pulse(step: u64) -> ClockFrame {
    ClockFrame {
        step,
        phase: 0.0,
        started: true,
    }
}

#[test]
fn key_selection_is_seeded_and_respects_allowed_scales() {
    let config = config();
    assert_eq!(config.music.scales, [Scale::Minor]);
    let mut roots = [false; 12];

    for seed in 0..128 {
        let key = Key::select(&config.music.scales, seed);
        assert_eq!(key.scale, Scale::Minor);
        assert_eq!(key, Key::select(&config.music.scales, seed));
        roots[key.tonic as usize] = true;
    }

    assert!(roots.into_iter().all(|selected| selected));
    assert_eq!(Key::select(&[Scale::Dorian], 42).scale, Scale::Dorian);
}

#[test]
fn chords_change_only_on_pulses_and_stay_in_the_session_scale() {
    let config = config();
    let mut p = config.music.harmony;
    p.evolve = 1.0;
    p.pace = 0.0;
    p.breath = 1.0;

    for scale in [
        Scale::Minor,
        Scale::Major,
        Scale::Dorian,
        Scale::Phrygian,
        Scale::HarmonicMinor,
    ] {
        let key = Key { tonic: 6, scale };
        let mut harmony = Harmony::new(key, 2, 42, p);
        let allowed = std::array::from_fn::<_, 7, _>(|degree| (6 + scale.step(degree as u8)) % 12);
        let mut count = 0;

        for step in 0..256 {
            let chord = harmony.tick(pulse(step), p, [0.0, 0.0, 1.0, 0.0, 0.0, 0.0]);
            if let Some(chord) = chord {
                assert_eq!(step % 4, 0);
                assert!(chord.notes().windows(2).all(|notes| notes[0] < notes[1]));
                assert!(
                    chord
                        .notes()
                        .iter()
                        .all(|note| allowed.contains(&(note % 12)))
                );
                assert!(
                    chord
                        .notes()
                        .iter()
                        .any(|note| note % 12 == bass_pitch(chord) % 12)
                );
                count += 1;
            }
            assert!(
                harmony
                    .tick(
                        ClockFrame {
                            started: false,
                            ..pulse(step)
                        },
                        p,
                        [1.0 / 6.0; 6]
                    )
                    .is_none()
            );
        }

        assert_eq!(count, 64);
    }
}

#[test]
fn bass_follows_sustained_chords_and_preserves_rests() {
    let config = config();
    let key = Key {
        tonic: 0,
        scale: Scale::Minor,
    };
    let mut harmony = Harmony::new(key, 2, 42, config.music.harmony);
    let chord = harmony
        .tick(pulse(0), config.music.harmony, [1.0 / 6.0; 6])
        .unwrap();
    let mut follower = BassFollower::new(1000);
    follower.set_chord(chord);
    assert!(
        matches!(follower.tick(0.0), Some(NoteMessage::On { note, .. }) if note == bass_pitch(chord))
    );
    assert!(follower.tick(0.0).is_none());
    assert!(matches!(follower.stop(), Some(NoteMessage::Off { .. })));

    let mut on = 0;
    let mut off = 0;
    for _ in 0..4000 {
        match follower.tick(1.0) {
            Some(NoteMessage::On { .. }) => on += 1,
            Some(NoteMessage::Off { .. }) => off += 1,
            _ => {}
        }
    }

    assert!(on > 3 && off > 3);
}

#[test]
fn pad_releases_old_notes_into_stereo_tails() {
    let config = config();
    let mut pad = Pad::new(48_000, config.pad.parameters, 42);
    pad.note(NoteMessage::On {
        id: 0,
        note: 52,
        velocity: 0.78,
    });
    let mut peak = 0.0_f32;
    let mut stereo = false;

    for _ in 0..48_000 {
        let frame = pad.next_sample();
        peak = peak.max(frame[0].abs());
        stereo |= (frame[0] - frame[1]).abs() > 0.001;
        assert!(
            frame
                .iter()
                .all(|sample| sample.is_finite() && sample.abs() <= 0.88)
        );
    }

    assert!(peak > 0.05 && stereo);
    pad.note(NoteMessage::Off { id: 0 });
    pad.note(NoteMessage::On {
        id: 0,
        note: 59,
        velocity: 0.78,
    });
    assert!(pad.next_sample().iter().any(|sample| sample.abs() > 1e-4));
}

#[test]
fn engine_generates_pad_and_bass_without_manual_notes() {
    for (pad, bass) in [(true, false), (false, true), (true, true)] {
        let config = config();
        let (mut engine, _) = Engine::new(48_000, config, 42);
        let controls = Controls::default();
        controls.set_pad_enabled(pad);
        controls.set_bass_follow_enabled(bass);
        let mut frames = [[0.0; 2]; 8192];
        let mut peak = 0.0_f32;

        for _ in 0..8 {
            engine.render(&controls, &mut frames);
            for sample in frames.iter().flatten() {
                assert!(sample.is_finite() && sample.abs() <= 0.72);
                peak = peak.max(sample.abs());
            }
        }

        assert!(peak > 0.01);
        assert!(controls.bars() > 0.0);
    }
}

#[test]
fn rejects_empty_scale_list_and_invalid_pad_controls() {
    let valid = include_str!("../../web/config.toml");
    assert!(
        Config::parse(&valid.replace("scales = [\"minor\"]", "scales = []"))
            .unwrap_err()
            .contains("music.scales")
    );
    assert!(
        Config::parse(&valid.replace("bloom = 0.38", "bloom = 1.2"))
            .unwrap_err()
            .contains("pad.parameters.timbre.bloom")
    );
}

#[test]
fn requested_identity_waits_for_the_next_chord_boundary() {
    use lacuna_lib::music::harmony::{HarmonyIdentity, Palette};

    let config = config();
    let mut parameters = config.music.harmony;
    parameters.pace = 0.0;
    parameters.breath = 1.0;
    let initial = Key {
        tonic: 0,
        scale: Scale::Minor,
    };
    let mut harmony = Harmony::new(initial, 2, 42, parameters);
    let weights = [1.0 / 6.0; 6];
    let first = harmony.tick(pulse(0), parameters, weights).unwrap();

    let key = Key {
        tonic: 6,
        scale: Scale::Major,
    };
    harmony.request_identity(
        HarmonyIdentity {
            key,
            register: 1,
            palette: Palette::Luminous,
        },
        true,
    );
    for step in 1..4 {
        assert!(harmony.tick(pulse(step), parameters, weights).is_none());
        assert_eq!(harmony.current(), Some(first));
    }

    let chord = harmony.tick(pulse(4), parameters, weights).unwrap();
    let allowed =
        std::array::from_fn::<_, 7, _>(|degree| (key.tonic + key.scale.step(degree as u8)) % 12);
    assert!(
        chord
            .notes()
            .iter()
            .all(|note| allowed.contains(&(note % 12)))
    );
}

#[test]
fn panic_favors_dense_diatonic_clusters_even_with_a_consonant_identity() {
    use lacuna_lib::music::harmony::{HarmonyIdentity, Palette};

    let config = config();
    let key = Key {
        tonic: 0,
        scale: Scale::Minor,
    };
    let parameters = config.emotions.panic.harmony;
    let mut harmony = Harmony::new(key, 2, 42, parameters);
    harmony.request_identity(
        HarmonyIdentity {
            key,
            register: 2,
            palette: Palette::Luminous,
        },
        false,
    );
    let mut chords = 0;
    let mut previous_root: Option<u8> = None;

    for step in 0..128 {
        let Some(chord) = harmony.tick(pulse(step), parameters, [0.0, 0.0, 1.0, 0.0, 0.0, 0.0])
        else {
            continue;
        };

        assert_eq!(chord.notes().len(), 6);
        assert!(chord.notes()[0] >= 60);
        let root = chord.notes()[0] % 12;
        if let Some(previous) = previous_root {
            let distance = |pitch: u8| {
                let interval = pitch.abs_diff(previous);
                interval.min(12 - interval)
            };
            assert_ne!(root, previous);
            if (0..7).any(|degree| matches!(distance(key.scale.step(degree)), 1 | 6)) {
                assert!(matches!(distance(root), 1 | 6));
            }
        }
        previous_root = Some(root);
        assert!(chord.notes().windows(2).any(|pair| pair[1] - pair[0] == 1));
        assert!(
            chord
                .notes()
                .iter()
                .all(|note| (0..7).any(|degree| key.scale.step(degree) == note % 12))
        );
        chords += 1;
    }

    assert!(chords > 20);
}
