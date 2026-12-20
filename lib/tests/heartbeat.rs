use lacuna_lib::audio::{Controls, Heartbeat};

#[test]
fn output_is_bounded_and_mute_reaches_trace() {
    let controls = Controls::default();
    let mut engine = Heartbeat::new(48_000);
    let mut peak = 0.0_f32;
    for _ in 0..4096 {
        let [left, right] = engine.next_frame(&controls);

        assert!(left.is_finite() && right.is_finite());
        assert!(left.abs() <= 0.72 && right.abs() <= 0.72);

        peak = peak.max(left.abs()).max(right.abs());
    }

    assert!(peak > 0.01);

    controls.set_muted(true);

    for _ in 0..4096 {
        engine.next_frame(&controls);
    }

    assert_eq!(engine.next_frame(&controls), [0.0; 2]);
    assert!(controls.trace().iter().all(|frame| *frame == [0.0; 2]));
}

#[test]
fn volume_and_mute_are_independent() {
    let controls = Controls::default();
    let mut engine = Heartbeat::new(44_100);

    controls.set_volume(0.0);

    for _ in 0..2048 {
        assert_eq!(engine.next_frame(&controls), [0.0; 2]);
    }

    controls.set_muted(true);
    controls.set_volume(1.0);

    for _ in 0..2048 {
        engine.next_frame(&controls);
    }

    assert_eq!(engine.next_frame(&controls), [0.0; 2]);

    controls.set_muted(false);

    let peak = (0..2048)
        .map(|_| engine.next_frame(&controls)[0].abs())
        .fold(0.0_f32, f32::max);

    assert!(peak > 0.2 && peak <= 0.24);
}
