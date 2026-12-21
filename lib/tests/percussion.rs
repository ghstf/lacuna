use lacuna_lib::{
    audio::{Controls, Engine},
    config::Config,
    effects::compressor::{Compressor, CompressorParameters},
    music::{
        clock::Clock,
        rhythm::{Rhythm, STEPS, Strike},
    },
};

fn config() -> Config {
    Config::parse(include_str!("../../web/config.toml")).unwrap()
}

#[test]
fn shared_clock_emits_sample_timed_sixteenths_at_both_rates() {
    for rate in [44_100, 48_000] {
        let mut clock = Clock::new(rate, 110.0);
        let samples_per_step = f64::from(rate) * 60.0 / (110.0 * 4.0);
        let mut pulses = 0;

        for frame in 0..(samples_per_step * 65.0) as u64 {
            let tick = clock.tick();

            if tick.started {
                assert_eq!(tick.step, pulses);
                assert!((frame as f64 - samples_per_step * pulses as f64).abs() <= 1.0);
                pulses += 1;
            }
        }

        assert_eq!(pulses, 65);
        assert!((clock.bars() - 65.0 / 16.0).abs() < 0.001);
    }
}

fn phrase(
    clock: &mut Clock,
    rhythm: &mut Rhythm,
    density: f32,
    evolve: f32,
) -> Vec<(usize, usize, Strike)> {
    let mut hits = Vec::new();

    // At 120 BPM and 1024 Hz, a sixteenth lasts exactly 128 samples.
    for frame in 0..STEPS * 128 {
        for (lane, strike) in rhythm
            .tick(clock.tick(), density, 1.0, evolve)
            .into_iter()
            .enumerate()
        {
            if strike.velocity > 0.0 {
                hits.push((frame, lane, strike));
            }
        }
    }

    hits
}

#[test]
fn phrase_repeats_and_density_preserves_anchors() {
    let mut rhythm = Rhythm::new(42);
    let mut clock = Clock::new(1024, 120.0);
    let first = phrase(&mut clock, &mut rhythm, 0.5, 0.0);
    let second = phrase(&mut clock, &mut rhythm, 0.5, 0.0);
    assert_eq!(first, second);

    let sparse = phrase(&mut clock, &mut rhythm, 0.0, 0.0);
    let dense = phrase(&mut clock, &mut rhythm, 1.0, 0.0);
    assert_eq!(sparse.len(), 8);
    for bar in 0..4 {
        let start = bar * 16 * 128;
        assert!(
            sparse
                .iter()
                .any(|(frame, lane, _)| *frame == start && *lane == 0)
        );
        assert!(
            sparse
                .iter()
                .any(|(frame, lane, _)| *frame == start + 8 * 128 && *lane == 1)
        );
    }
    assert!(dense.len() > first.len() && dense.len() < 180);

    for hit in &sparse {
        assert!(dense.contains(hit));
    }

    let evolved = phrase(&mut clock, &mut rhythm, 1.0, 1.0);
    assert_ne!(dense, evolved);

    for hit in &sparse {
        assert!(evolved.contains(hit));
    }
}

#[test]
fn percussion_is_stereo_and_silencing_it_does_not_stop_clock() {
    let config = config();
    let controls = Controls::default();
    let (mut engine, _) = Engine::new(48_000, config, 42);
    let mut frames = [[0.0; 2]; 4096];

    controls.set_percussion_enabled(true);
    engine.render(&controls, &mut frames);
    assert!(frames.iter().any(|frame| frame[0].abs() > 0.05));
    assert!(frames.iter().any(|frame| frame[0] != frame[1]));
    assert!(
        frames
            .iter()
            .flatten()
            .all(|sample| sample.is_finite() && sample.abs() <= 0.72)
    );

    let before = controls.bars();
    controls.set_percussion_enabled(false);
    controls.new_percussion_pattern();

    for _ in 0..12 {
        engine.render(&controls, &mut frames);
    }

    assert!(controls.bars() > before);
    assert!(frames.iter().flatten().all(|sample| sample.abs() < 1e-5));
}

#[test]
fn drum_attacks_bypass_compression_and_kick_ducks_only_instruments() {
    let mut compressor = Compressor::new(
        48_000,
        CompressorParameters {
            squash: 0.75,
            tone: 0.5,
            duck: 1.0,
        },
    );
    let mut output = [0.0; 2];

    for _ in 0..4800 {
        output = compressor.sample([0.0; 2], [0.2, -0.1], 1.0);
    }

    assert_eq!(output, [0.4, -0.2]);

    let mut compressor = Compressor::new(
        48_000,
        CompressorParameters {
            squash: 0.0,
            tone: 0.5,
            duck: 1.0,
        },
    );

    for _ in 0..4800 {
        output = compressor.sample([0.2, -0.1], [0.0; 2], 1.0);
    }

    assert!((output[0] - 0.1).abs() < 0.001);
    assert!((output[1] + output[0] * 0.5).abs() < 1e-6);
}

#[test]
fn validates_tempo_and_percussion_settings() {
    let valid = include_str!("../../web/config.toml");
    assert!(
        Config::parse(&valid.replace("tempo = 110.0", "tempo = 0.0"))
            .unwrap_err()
            .contains("music.tempo")
    );
    assert!(
        Config::parse(&valid.replace("density = 0.28", "density = 1.1"))
            .unwrap_err()
            .contains("percussion.density")
    );
}
