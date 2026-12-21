use lacuna_lib::{
    config::Config,
    performance::{BassFamily, BassPerformance},
};

fn performance(seed: u32) -> BassPerformance {
    let config = Config::parse(include_str!("../../web/config.toml")).unwrap();

    BassPerformance::new(&config.bass, seed)
}

#[test]
fn family_transition_uses_twenty_eight_bar_smoothstep() {
    let mut performance = performance(42);
    let initial = performance.current();

    performance.select(BassFamily::Buzz);
    assert_eq!(performance.current(), initial);

    performance.advance(14.0);
    let halfway = performance.current();
    performance.advance(14.0);
    let destination = performance.current();

    assert_eq!(performance.family(), BassFamily::Buzz);
    assert!(!performance.is_transitioning());
    assert!((halfway.morph - (initial.morph + destination.morph) * 0.5).abs() < 1e-6);
    assert!((0.90..=0.98).contains(&destination.morph));
    assert!((0.55..=0.65).contains(&destination.drive));
}

#[test]
fn repeated_morph_retargets_from_current_value_and_keeps_family() {
    let mut performance = performance(123);
    performance.select(BassFamily::Reed);
    performance.advance(8.0);

    let current = performance.current();
    performance.morph();
    assert_eq!(performance.current(), current);
    assert_eq!(performance.family(), BassFamily::Reed);

    performance.advance(28.0);
    let first = performance.current();
    assert!((0.62..=0.70).contains(&first.morph));

    performance.morph();
    performance.advance(28.0);
    let second = performance.current();
    assert!((0.62..=0.70).contains(&second.morph));
    assert_ne!(first, second);
}

#[test]
fn config_rejects_invalid_family_ranges() {
    let valid = include_str!("../../web/config.toml");
    let invalid = valid.replace("radius = 0.04", "radius = -0.04");
    assert!(
        Config::parse(&invalid)
            .unwrap_err()
            .contains("bass.families.round.morph.radius")
    );

    let invalid = valid.replace("transition_bars = 28.0", "transition_bars = 0.0");
    assert!(
        Config::parse(&invalid)
            .unwrap_err()
            .contains("bass.transition_bars")
    );
}

#[test]
fn identity_rebirth_changes_every_family_and_morph_preserves_harmony() {
    use lacuna_lib::performance::{identity::Identity, sound::SoundTargets};

    let config = Config::parse(include_str!("../../web/config.toml")).unwrap();
    let baseline = SoundTargets::new(&config);
    let mut identity = Identity::new(&config, 42);
    let old = identity.harmony();

    identity.rebirth(&baseline);
    let families = identity.families();
    assert!(families.iter().all(|family| *family != 0));
    assert_ne!(old.key.tonic, identity.harmony().key.tonic);
    assert!(config.music.scales.contains(&identity.harmony().key.scale));

    let initial = identity.advance(baseline, 0.0);
    assert_eq!(initial.bass, baseline.bass);
    assert_eq!(
        initial.noise.parameters.timbre.texture,
        baseline.noise.parameters.timbre.texture
    );
    let midway = identity.advance(baseline, 14.0);
    let harmony = identity.harmony();
    identity.morph(&baseline);
    let retargeted = identity.advance(baseline, 0.0);
    assert_eq!(midway.bass, retargeted.bass);
    assert_eq!(midway.pad.timbre.bloom, retargeted.pad.timbre.bloom);
    assert_eq!(
        midway.strings.parameters.timbre.material,
        retargeted.strings.parameters.timbre.material
    );
    assert_eq!(midway.percussion.tone, retargeted.percussion.tone);
    assert_eq!(
        midway.bell.parameters.timbre.hum,
        retargeted.bell.parameters.timbre.hum
    );
    assert_eq!(
        midway.noise.parameters.timbre.texture,
        retargeted.noise.parameters.timbre.texture
    );
    identity.advance(baseline, 28.0);
    assert!(!identity.is_transitioning());
    assert_eq!(identity.families(), families);
    assert_eq!(identity.harmony(), harmony);
}

#[test]
fn playback_gate_freezes_clock_until_opened() {
    use lacuna_lib::audio::{Controls, Engine};

    let config = Config::parse(include_str!("../../web/config.toml")).unwrap();
    let (mut engine, _) = Engine::new(48_000, config, 42);
    let controls = Controls::default();
    controls.set_playing(false);
    controls.set_noise_enabled(true);
    let mut frames = [[1.0; 2]; 256];

    engine.render(&controls, &mut frames);
    assert_eq!(controls.bars(), 0.0);
    assert!(frames.iter().all(|frame| *frame == [0.0; 2]));
    controls.set_playing(true);
    engine.render(&controls, &mut frames);
    assert!(controls.bars() > 0.0);
}

#[test]
fn gestures_require_straight_dominant_axis() {
    use glam::Vec2;
    use lacuna_lib::performance::gesture::{Gesture, recognize};

    assert_eq!(
        recognize(&[Vec2::ZERO, Vec2::new(100.0, 5.0)]),
        Some(Gesture::Morph)
    );
    assert_eq!(
        recognize(&[Vec2::new(3.0, 100.0), Vec2::ZERO]),
        Some(Gesture::Rebirth)
    );
    assert_eq!(recognize(&[Vec2::ZERO, Vec2::splat(100.0)]), None);
    assert_eq!(recognize(&[Vec2::ZERO, Vec2::new(10.0, 0.0)]), None);
    assert_eq!(
        recognize(&[Vec2::ZERO, Vec2::new(100.0, 0.0), Vec2::new(30.0, 0.0)]),
        None
    );
}

#[test]
fn rebirth_coil_can_be_interrupted_by_drag() {
    use glam::Vec2;
    use lacuna_lib::performance::field::EmotionField;

    let config = Config::parse(include_str!("../../web/config.toml")).unwrap();
    let mut field = EmotionField::new(config.emotions, 42);
    field.opening();
    let opening = field.position();
    assert!(opening.length() <= 1.0);
    field.rebirth(28.0);
    field.advance(14.0, 30.0);
    assert_ne!(field.position(), opening);
    assert!(field.position().length() <= 1.0);
    field.drag(Vec2::X);
    field.release();
    field.advance(1.0, 2.0);
    assert_eq!(field.target(), Vec2::X);
    assert!(!field.wandering());
}

#[test]
fn morph_glow_is_independent_of_rebirth_and_clears_when_retargeted() {
    use lacuna_lib::performance::{identity::Identity, sound::SoundTargets};

    let config = Config::parse(include_str!("../../web/config.toml")).unwrap();
    let baseline = SoundTargets::new(&config);
    let mut identity = Identity::new(&config, 42);

    identity.rebirth(&baseline);
    identity.advance(baseline, 4.0);
    assert!(identity.is_transitioning());
    assert_eq!(identity.morph_strength(), 0.0);

    identity.morph(&baseline);
    identity.advance(baseline, 1.0);
    assert_eq!(identity.morph_strength(), 1.0);

    identity.morph(&baseline);
    assert_eq!(identity.morph_strength(), 1.0);
    identity.rebirth(&baseline);
    assert_eq!(identity.morph_strength(), 0.0);
}

#[test]
fn rebirth_trail_ends_at_the_lifeform_and_disappears_on_drag() {
    use glam::Vec2;
    use lacuna_lib::performance::field::EmotionField;

    let config = Config::parse(include_str!("../../web/config.toml")).unwrap();
    let mut field = EmotionField::new(config.emotions, 42);
    field.opening();
    assert!(field.rebirth_trail().is_none());

    field.rebirth(28.0);
    field.advance(14.0, 30.0);
    let (trail, opacity) = field.rebirth_trail().unwrap();
    assert_eq!(opacity, 1.0);
    assert_eq!(*trail.last().unwrap(), field.position());
    assert_ne!(trail[0], field.position());
    assert!(trail.iter().all(|point| point.length() <= 1.000_001));

    field.drag(Vec2::X);
    assert!(field.rebirth_trail().is_none());
}

#[test]
fn rebirth_destinations_are_seeded_and_vary_across_the_field() {
    use lacuna_lib::performance::field::EmotionField;

    let config = Config::parse(include_str!("../../web/config.toml")).unwrap();
    let mut field = EmotionField::new(config.emotions, 42);
    let mut replica = EmotionField::new(config.emotions, 42);
    field.opening();
    replica.opening();
    assert_eq!(field.position(), replica.position());

    let mut quadrants = [false; 4];
    for _ in 0..32 {
        let previous = field.position();
        field.rebirth(28.0);
        replica.rebirth(28.0);
        field.advance(28.0, 60.0);
        replica.advance(28.0, 60.0);

        let destination = field.position();
        assert_eq!(destination, replica.position());
        assert_eq!(destination, field.target());
        assert_ne!(destination, previous);
        assert!(destination.length() > 0.0 && destination.length() <= 1.0);
        assert!(field.wandering());
        quadrants[usize::from(destination.x > 0.0) + 2 * usize::from(destination.y > 0.0)] = true;
    }
    assert!(quadrants.into_iter().all(|visited| visited));
}
