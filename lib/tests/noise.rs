use lacuna_lib::{
    audio::{Controls, Engine},
    config::Config,
    performance::{
        field::{EmotionField, anchor},
        sound::{EmotionSound, SoundTargets},
    },
    voices::noise::{Noise, NoiseTargets},
};

fn config() -> Config {
    Config::parse(include_str!("../../web/config.toml")).unwrap()
}

fn dry_noise() -> NoiseTargets {
    let mut targets = config().noise;
    targets.drive_reverb.mix = 0.0;
    targets.drive_reverb.drive = 0.0;
    targets.reverb.mix = 0.0;
    targets.parameters.eq.low_cut = 0.0;

    targets
}

#[test]
fn six_noise_textures_are_distinct_and_seeded() {
    let mut targets = dry_noise();
    let p = &mut targets.parameters.timbre;
    p.mix_a = 0.0;
    p.mix_b = 0.0;
    p.mix_c = 0.0;
    p.composite = 1.0;

    let mut previous: Option<Vec<f32>> = None;
    for index in 0..6 {
        targets.parameters.timbre.texture = index as f32 / 5.0;
        let mut noise = Noise::new(48_000, targets, 42);
        let mut repeat = Noise::new(48_000, targets, 42);
        let mut samples = Vec::new();

        for _ in 0..4096 {
            let sample = noise.next_sample(true);
            assert_eq!(sample, repeat.next_sample(true));
            assert!(sample.iter().all(|value| value.is_finite()));
            samples.push(sample[0]);
        }

        if let Some(previous) = previous {
            let difference: f32 = samples
                .iter()
                .zip(previous)
                .map(|(a, b)| (a - b).abs())
                .sum();
            assert!(difference > 1.0);
        }
        previous = Some(samples);
    }
}

#[test]
fn source_low_cut_removes_low_carrier_energy() {
    let mut targets = dry_noise();
    let p = &mut targets.parameters.timbre;
    p.rate_a = 0.0;
    p.mix_a = 1.0;
    p.mix_b = 0.0;
    p.mix_c = 0.0;
    p.composite = 0.0;
    p.harmonic_feedback = 0.0;
    p.drive_feedback = 0.0;
    p.drive = 0.0;
    p.band_95 = 0.0;
    p.band_210 = 0.0;
    p.band_460 = 0.0;
    p.band_1050 = 0.0;
    p.band_2500 = 0.0;
    p.band_5800 = 0.0;
    let mut full = Noise::new(48_000, targets, 42);
    targets.parameters.eq.low_cut = 1.0;
    let mut cut = Noise::new(48_000, targets, 42);
    let mut energy = [0.0_f32; 2];

    for frame in 0..48_000 {
        let a = full.next_sample(true)[0];
        let b = cut.next_sample(true)[0];
        if frame >= 24_000 {
            energy[0] += a * a;
            energy[1] += b * b;
        }
    }

    assert!(energy[0] > 0.1 && energy[1] < energy[0] * 0.2, "{energy:?}");
}

#[test]
fn extreme_feedback_remains_finite_and_noise_has_stereo_tails() {
    let mut targets = config().noise;
    targets.parameters.timbre.harmonic_feedback = 1.0;
    targets.parameters.timbre.drive_feedback = 1.0;
    targets.parameters.timbre.drive = 1.0;
    targets.parameters.timbre.texture = 1.0;
    targets.reverb.mix = 1.0;
    targets.reverb.decay = 0.95;
    let mut noise = Noise::new(48_000, targets, 42);
    let mut quiet = Noise::new(48_000, targets, 42);
    let mut stereo = false;
    let mut tail_peak = 0.0_f32;

    for frame in 0..96_000 {
        let output = noise.next_sample(frame < 24_000);
        assert!(output.iter().all(|sample| sample.is_finite()));
        assert_eq!(quiet.next_sample(false), [0.0; 2]);
        if frame > 48_000 {
            stereo |= (output[0] - output[1]).abs() > 0.001;
            tail_peak = tail_peak.max(output[0].abs());
        }
    }

    assert!(stereo && tail_peak > 0.001);
}

#[test]
fn emotion_field_shapes_noise_and_pad_external_space() {
    let config = config();
    let mut field = EmotionField::new(config.emotions, 42);
    let mut sound = EmotionSound::new(&config, 43);

    field.drag(anchor(2));
    field.advance(0.0, 120.0);
    let panic = sound.advance(&field, 0.0, 120.0);
    field.drag(anchor(4));
    field.advance(0.0, 120.0);
    let void = sound.advance(&field, 0.0, 120.0);

    assert!(panic.noise.parameters.timbre.texture > void.noise.parameters.timbre.texture + 0.4);
    assert!(panic.noise.parameters.timbre.drive > void.noise.parameters.timbre.drive + 0.3);
    assert!(panic.gains.noise > void.gains.noise * 5.0);
    assert!(void.noise.reverb.decay > panic.noise.reverb.decay);
    assert!(void.pad_reverb.mix > panic.pad_reverb.mix);
    assert!(void.pad_reverb.decay > panic.pad_reverb.decay);
}

#[test]
fn pad_external_reverb_is_applied_independently() {
    let config = config();
    let mut dry = SoundTargets::new(&config);
    dry.pad_reverb.mix = 0.0;
    let mut wet = dry;
    wet.pad_reverb.mix = 1.0;
    let (mut dry_engine, mut dry_output) = Engine::new(48_000, config, 42);
    let (mut wet_engine, mut wet_output) = Engine::new(48_000, self::config(), 42);
    let controls = Controls::default();
    let wet_controls = Controls::default();
    controls.set_pad_enabled(true);
    wet_controls.set_pad_enabled(true);
    dry_output.publish(dry);
    wet_output.publish(wet);
    let mut a = [[0.0; 2]; 4096];
    let mut b = [[0.0; 2]; 4096];
    let mut difference = 0.0_f32;

    for _ in 0..16 {
        dry_engine.render(&controls, &mut a);
        wet_engine.render(&wet_controls, &mut b);
        difference += a
            .iter()
            .flatten()
            .zip(b.iter().flatten())
            .map(|(a, b)| (a - b).abs())
            .sum::<f32>();
    }

    assert!(difference > 10.0);
}

#[test]
fn full_ensemble_renders_six_voices_and_respects_master_mute() {
    let config = config();
    let mut field = EmotionField::new(config.emotions, 42);
    let mut sound = EmotionSound::new(&config, 43);
    let (mut engine, mut output) = Engine::new(48_000, config, 44);
    let controls = Controls::default();
    controls.set_noise_enabled(true);
    controls.set_bell_enabled(true);
    controls.set_pad_enabled(true);
    controls.set_bass_follow_enabled(true);
    controls.set_percussion_enabled(true);
    controls.set_strings_enabled(true);
    let mut frames = [[0.0; 2]; 4096];
    let mut peak = 0.0_f32;
    let mut previous = 0.0;

    for index in 0..48 {
        if index == 16 {
            field.drag(anchor(2));
        }
        if index == 32 {
            field.drag(anchor(4));
        }
        let bars = controls.bars();
        let elapsed = (bars - previous) as f32;
        previous = bars;
        field.advance(elapsed, elapsed * 240.0 / 110.0);
        output.publish(sound.advance(&field, elapsed, elapsed * 240.0 / 110.0));
        engine.render(&controls, &mut frames);

        for sample in frames.iter().flatten() {
            assert!(sample.is_finite() && sample.abs() <= 0.72);
            peak = peak.max(sample.abs());
        }
    }

    assert!(peak > 0.05);
    controls.set_muted(true);
    engine.render(&controls, &mut frames);
    assert_eq!(frames[4095], [0.0; 2]);
}

#[test]
fn invalid_noise_and_reverb_configuration_reports_full_paths() {
    let valid = include_str!("../../web/config.toml");
    assert!(
        Config::parse(&valid.replace("rate_a = 0.27", "rate_a = 1.1"))
            .unwrap_err()
            .contains("noise.parameters.timbre.rate_a")
    );
    assert!(
        Config::parse(&valid.replace("low_cut = 0.5", "low_cut = -0.5"))
            .unwrap_err()
            .contains("noise.parameters.eq.low_cut")
    );
    assert!(
        Config::parse(&valid.replace("[pad.reverb]\nmix = 0.38", "[pad.reverb]\nmix = 2.0"))
            .unwrap_err()
            .contains("pad.reverb.mix")
    );
}

#[test]
fn noise_carrier_crossfades_fixed_frequencies_without_a_pitch_sweep() {
    let mut targets = dry_noise();
    let p = &mut targets.parameters.timbre;
    p.rate_a = 0.3;
    p.mix_a = 1.0;
    p.mix_b = 0.0;
    p.mix_c = 0.0;
    p.composite = 0.0;
    p.harmonic_feedback = 0.0;
    p.drive_feedback = 0.0;
    p.drive = 0.0;
    p.band_95 = 0.0;
    p.band_210 = 0.0;
    p.band_460 = 0.0;
    p.band_1050 = 0.0;
    p.band_2500 = 0.0;
    p.band_5800 = 0.0;

    let mut noise = Noise::new(48_000, targets, 42);
    for _ in 0..24_000 {
        noise.next_sample(true);
    }
    targets.parameters.timbre.rate_a = 0.6;
    noise.set_targets(targets);
    for _ in 0..56_000 {
        noise.next_sample(true);
    }
    // Near the midpoint of the fade, both endpoint frequencies should be present.
    let samples: Vec<_> = (0..8_000).map(|_| noise.next_sample(true)[0]).collect();
    let frequency = |rate: f32| 14.0 * (6.3 * rate).exp();
    let magnitude = |hz: f32| {
        let (sine, cosine) =
            samples
                .iter()
                .enumerate()
                .fold((0.0, 0.0), |(sine, cosine), (index, sample)| {
                    let phase = std::f32::consts::TAU * hz * index as f32 / 48_000.0;
                    (sine + sample * phase.sin(), cosine + sample * phase.cos())
                });

        sine.hypot(cosine)
    };
    let low = magnitude(frequency(0.3));
    let high = magnitude(frequency(0.6));
    let middle = magnitude(frequency(0.45));

    assert!(low > 10.0 && high > 10.0, "{low}, {high}");
    assert!(low.min(high) > middle * 5.0, "{low}, {high}, {middle}");
}

#[test]
fn feedback_is_stronger_in_grief_dread_and_panic_than_in_quiet_regions() {
    let config = config();
    let mut field = EmotionField::new(config.emotions, 42);
    let mut sound = EmotionSound::new(&config, 43);
    let mut mood = |index| {
        field.drag(anchor(index));
        field.advance(0.0, 120.0);

        sound.advance(&field, 0.0, 120.0)
    };

    let grief = mood(0);
    let dread = mood(1);
    let panic = mood(2);
    let bloom = mood(3);
    let void = mood(4);
    let dream = mood(5);
    for loud in [grief, dread, panic] {
        for quiet in [bloom, void, dream] {
            assert!(
                loud.noise.parameters.timbre.harmonic_feedback
                    > quiet.noise.parameters.timbre.harmonic_feedback
            );
            assert!(
                loud.noise.parameters.timbre.drive_feedback
                    > quiet.noise.parameters.timbre.drive_feedback
            );
        }
    }
    assert!(void.gains.noise < 0.03);
}

#[test]
fn repeated_rate_requests_preserve_the_current_crossfade() {
    let mut targets = dry_noise();
    let mut noise = Noise::new(8_000, targets, 42);
    let mut repeat = Noise::new(8_000, targets, 42);
    targets.parameters.timbre.rate_a = 0.6;
    noise.set_targets(targets);
    repeat.set_targets(targets);

    for _ in 0..4_000 {
        assert_eq!(noise.next_sample(true), repeat.next_sample(true));
    }

    targets.parameters.timbre.rate_a = 0.12;
    noise.set_targets(targets);
    for _ in 0..8_000 {
        assert_eq!(noise.next_sample(true), repeat.next_sample(true));
    }

    // The pending rate takes effect once the ongoing 2.5-second fade completes.
    let mut difference = 0.0;
    for _ in 0..24_000 {
        difference += (noise.next_sample(true)[0] - repeat.next_sample(true)[0]).abs();
    }

    assert!(difference > 1.0);
}
