use lacuna_lib::{
    audio::{Controls, Engine},
    config::Config,
};

fn engine(rate: u32) -> Engine {
    Engine::new(
        rate,
        Config::parse(include_str!("../../web/config.toml")).unwrap(),
    )
}

#[test]
fn output_is_bounded_and_mute_reaches_trace() {
    let controls = Controls::default();
    let mut engine = engine(48_000);
    let mut frames = [[0.0; 2]; 4096];

    engine.render(&controls, &mut frames);

    assert!(frames.iter().all(|frame| *frame == [0.0; 2]));

    controls.set_note(30, true);
    engine.render(&controls, &mut frames);

    let mut peak = 0.0_f32;

    for [left, right] in frames {
        assert_eq!(left, right);
        assert!(left.is_finite() && left.abs() <= 0.72);
        peak = peak.max(left.abs());
    }

    assert!(peak > 0.01);

    controls.set_muted(true);
    engine.render(&controls, &mut frames);

    assert_eq!(frames[4095], [0.0; 2]);
    assert!(controls.trace().iter().all(|frame| *frame == [0.0; 2]));
}

#[test]
fn volume_and_mute_are_independent() {
    let controls = Controls::default();
    let mut engine = engine(44_100);
    let mut frames = [[0.0; 2]; 4096];

    controls.set_volume(0.0);
    controls.set_note(30, true);
    engine.render(&controls, &mut frames);

    assert!(frames.iter().all(|frame| *frame == [0.0; 2]));

    controls.set_muted(true);
    controls.set_volume(1.0);
    engine.render(&controls, &mut frames);

    assert_eq!(frames[4095], [0.0; 2]);

    controls.set_muted(false);
    engine.render(&controls, &mut frames);

    let peak = frames
        .iter()
        .map(|frame| frame[0].abs())
        .fold(0.0_f32, f32::max);

    assert!(peak > 0.05 && peak <= 0.72);
}

#[test]
fn effect_chain_preserves_stereo_and_declared_order() {
    use lacuna_lib::effects::{Effect, EffectChain};

    struct Offset;
    impl Effect for Offset {
        fn process(&mut self, frame: [f32; 2]) -> [f32; 2] {
            frame.map(|sample| sample + 1.0)
        }
    }

    struct Double;
    impl Effect for Double {
        fn process(&mut self, frame: [f32; 2]) -> [f32; 2] {
            frame.map(|sample| sample * 2.0)
        }
    }

    let input = [0.25, -0.25];
    let mut empty = EffectChain::new(Vec::new());
    assert_eq!(empty.process(input), input);

    let mut chain = EffectChain::new(vec![Box::new(Offset), Box::new(Double)]);
    assert_eq!(chain.process(input), [2.5, 1.5]);
}
