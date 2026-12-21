use lacuna_lib::{
    config::Config,
    performance::{BassFamily, BassPerformance},
};

fn performance(seed: u32) -> BassPerformance {
    let config = Config::parse(include_str!("../../web/config.toml")).unwrap();

    BassPerformance::new(&config.bass, seed)
}

#[test]
fn family_transition_uses_sixty_second_smoothstep() {
    let mut performance = performance(42);
    let initial = performance.current();

    performance.select(BassFamily::Buzz);
    assert_eq!(performance.current(), initial);

    performance.advance(30.0);
    let halfway = performance.current();
    performance.advance(30.0);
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
    performance.advance(17.0);

    let current = performance.current();
    performance.morph();
    assert_eq!(performance.current(), current);
    assert_eq!(performance.family(), BassFamily::Reed);

    performance.advance(60.0);
    let first = performance.current();
    assert!((0.62..=0.70).contains(&first.morph));

    performance.morph();
    performance.advance(60.0);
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

    let invalid = valid.replace("transition_seconds = 60.0", "transition_seconds = 0.0");
    assert!(
        Config::parse(&invalid)
            .unwrap_err()
            .contains("bass.transition_seconds")
    );
}
