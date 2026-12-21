use lacuna_lib::{
    config::Config,
    notes::{HeldNotes, NoteMessage},
    voices::bass::{Bass, BassParameters, distortion::DistortionParameters},
};

#[test]
fn held_notes_release_by_identity_and_choose_lowest_pitch() {
    let mut held = HeldNotes::default();

    for (id, note) in [(1, 24), (2, 24), (3, 36)] {
        held.apply(NoteMessage::On {
            id,
            note,
            velocity: 1.0,
        });
    }

    assert_eq!(held.lowest().unwrap().note, 24);

    held.apply(NoteMessage::Off { id: 1 });
    assert_eq!(held.lowest().unwrap().id, 2);

    held.apply(NoteMessage::Off { id: 2 });
    assert_eq!(held.lowest().unwrap().note, 36);

    held.apply(NoteMessage::AllOff);
    assert!(held.lowest().is_none());
}

#[test]
fn bass_responds_to_notes_and_releases() {
    let mut bass = Bass::new(48_000, BassParameters::default(), bypass());

    assert!((0..1024).all(|_| bass.next_sample() == 0.0));

    bass.note(NoteMessage::On {
        id: 1,
        note: 30,
        velocity: 1.0,
    });

    let peak = (0..12_000)
        .map(|_| bass.next_sample().abs())
        .fold(0.0_f32, f32::max);

    assert!(peak > 0.05 && peak <= 0.95);

    bass.note(NoteMessage::Off { id: 1 });

    for _ in 0..240_000 {
        bass.next_sample();
    }

    assert!(bass.next_sample().abs() < 0.001);
}

#[test]
fn extreme_waveforms_remain_finite_and_audibly_distinct() {
    for rate in [44_100, 48_000] {
        let mut energies = Vec::new();

        for morph in [0.0, 1.0] {
            let mut bass = Bass::new(
                rate,
                BassParameters {
                    morph,
                    warp: 1.0,
                    sub: 0.0,
                    filter: 1.0,
                    resonance: 1.0,
                    motion: 0.0,
                    glide: 0.0,
                    release: 0.0,
                    level: 1.0,
                    ..BassParameters::default()
                },
                bypass(),
            );

            bass.note(NoteMessage::On {
                id: 0,
                note: 30,
                velocity: 1.0,
            });

            let energy: f32 = (0..16_384)
                .map(|_| {
                    let sample = bass.next_sample();
                    assert!(sample.is_finite() && sample.abs() <= 0.95);
                    sample * sample
                })
                .sum();

            assert!(energy > 1.0);
            energies.push(energy);
        }

        assert!((energies[0] - energies[1]).abs() > 1.0);
    }
}

#[test]
fn soundscape_definition_rejects_invalid_controls() {
    let valid = include_str!("../../web/config.toml");
    let definition = Config::parse(valid).unwrap();
    assert_eq!(definition.bass.parameters.morph, 0.35);

    let invalid = valid.replace("morph = 0.35", "morph = 1.5");
    let error = Config::parse(&invalid).unwrap_err();
    assert!(error.to_string().contains("bass.parameters.morph"));

    let invalid = valid.replace("drive = 0.5", "drive = 1.5");
    let error = Config::parse(&invalid).unwrap_err();
    assert!(error.to_string().contains("bass.distortion.drive"));
}

#[test]
fn shipped_definition_rejects_unknown_and_missing_parameters() {
    let valid = include_str!("../../web/config.toml");
    let invalid = valid.replace("morph = 0.35", "wrong = 0.35");
    assert!(Config::parse(&invalid).is_err());

    let invalid = valid
        .lines()
        .filter(|line| !line.starts_with("morph ="))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(Config::parse(&invalid).is_err());
}

fn bypass() -> DistortionParameters {
    DistortionParameters {
        enabled: false,
        ..DistortionParameters::default()
    }
}

#[test]
fn bass_distortion_is_part_of_the_voice_output() {
    let mut clean = Bass::new(48_000, BassParameters::default(), bypass());
    let mut dirty = Bass::new(
        48_000,
        BassParameters::default(),
        DistortionParameters::default(),
    );
    let note = NoteMessage::On {
        id: 1,
        note: 30,
        velocity: 1.0,
    };
    clean.note(note);
    dirty.note(note);

    let mut difference = 0.0;

    for _ in 0..24_000 {
        let raw = clean.next_sample();
        let distorted = dirty.next_sample();

        assert!(distorted.is_finite() && distorted.abs() <= 0.98);
        difference += (raw - distorted).abs();
    }

    assert!(difference > 1.0);
}

#[test]
fn distortion_clean_path_preserves_low_end() {
    let parameters = BassParameters {
        morph: 0.0,
        sub: 0.0,
        motion: 0.0,
        filter: 1.0,
        ..BassParameters::default()
    };
    let clean_only = DistortionParameters {
        dirty: 0.0,
        direct: 1.0,
        clean_pass: 0.0,
        ..DistortionParameters::default()
    };

    for rate in [44_100, 48_000] {
        let energy = |note, distortion| {
            let mut bass = Bass::new(rate, parameters, distortion);
            bass.note(NoteMessage::On {
                id: 0,
                note,
                velocity: 1.0,
            });

            (0..rate)
                .map(|_| bass.next_sample())
                .skip(rate as usize / 2)
                .map(|sample| sample * sample)
                .sum::<f32>()
        };

        // Compare clean-path gain against the same raw synth at each pitch.
        let bass_gain = energy(30, clean_only) / energy(30, bypass());
        let treble_gain = energy(100, clean_only) / energy(100, bypass());
        assert!(bass_gain > treble_gain * 100.0);
    }
}

#[test]
fn extreme_distortion_remains_bounded_and_releases() {
    let parameters = BassParameters {
        morph: 1.0,
        warp: 1.0,
        filter: 1.0,
        resonance: 1.0,
        release: 0.0,
        level: 1.0,
        ..BassParameters::default()
    };
    let distortion = DistortionParameters {
        drive: 1.0,
        dirty: 1.0,
        direct: 1.0,
        clean_pass: 1.0,
        low: 1.0,
        high: 1.0,
        headroom: 1.0,
        enabled: true,
    };

    for rate in [44_100, 48_000] {
        let mut bass = Bass::new(rate, parameters, distortion);
        bass.note(NoteMessage::On {
            id: 1,
            note: 30,
            velocity: 1.0,
        });

        for _ in 0..rate {
            let sample = bass.next_sample();
            assert!(sample.is_finite() && sample.abs() <= 0.98);
        }

        bass.note(NoteMessage::Off { id: 1 });

        for _ in 0..rate {
            bass.next_sample();
        }

        assert!(bass.next_sample().abs() < 1e-5);
    }
}

#[test]
fn disabled_distortion_ignores_its_sound_design_settings() {
    let parameters = BassParameters::default();
    let mut first = Bass::new(48_000, parameters, bypass());
    let mut second = Bass::new(
        48_000,
        parameters,
        DistortionParameters {
            drive: 1.0,
            dirty: 0.0,
            direct: 0.0,
            enabled: false,
            ..DistortionParameters::default()
        },
    );

    let note = NoteMessage::On {
        id: 0,
        note: 30,
        velocity: 1.0,
    };
    first.note(note);
    second.note(note);

    for _ in 0..12_000 {
        assert_eq!(first.next_sample(), second.next_sample());
    }
}
