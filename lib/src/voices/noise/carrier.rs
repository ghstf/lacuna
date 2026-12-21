/// Two square oscillators at fixed frequencies, with a smooth crossfade between them.
pub(super) struct Carrier {
    current: Oscillator,
    next: Option<Oscillator>,
    requested: f32,
    progress: f32,
    fade_step: f32,
}

#[derive(Clone, Copy)]
struct Oscillator {
    phase: f32,
    increment: f32,
}

impl Oscillator {
    fn sample(&mut self) -> f32 {
        self.phase = (self.phase + self.increment).fract();

        if self.phase < 0.5 { 1.0 } else { -1.0 }
    }
}

impl Carrier {
    pub(super) fn new(rate: f32, control: f32, phase: f32) -> Self {
        let increment = Self::increment(rate, control);

        Self {
            current: Oscillator { phase, increment },
            next: None,
            requested: increment,
            progress: 0.0,
            // A few seconds of overlap allows the mechanical tones to exchange
            // prominence while the rest of the instrument follows its longer ramp.
            fade_step: 1.0 / (rate * 2.5),
        }
    }

    fn increment(rate: f32, control: f32) -> f32 {
        // Exponential mapping covers 14 Hz to roughly 7.6 kHz.
        (14.0 * (6.3 * control).exp()).min(rate * 0.45) / rate
    }

    pub(super) fn set_rate(&mut self, rate: f32, control: f32) {
        self.requested = Self::increment(rate, control);
    }

    pub(super) fn sample(&mut self) -> f32 {
        if self.next.is_none() && self.requested != self.current.increment {
            self.next = Some(Oscillator {
                phase: self.current.phase,
                increment: self.requested,
            });
            self.progress = 0.0;
        }

        let current = self.current.sample();
        let Some(next) = &mut self.next else {
            return current;
        };

        let t = self.progress;
        let blend = t * t * (3.0 - 2.0 * t);
        let output = current + (next.sample() - current) * blend;
        self.progress = (self.progress + self.fade_step).min(1.0);

        if t == 1.0 {
            // Finish an ongoing fade before accepting the newest requested
            // frequency, so rapid retargets cannot interrupt a sounding oscillator.
            self.current = *next;
            self.next = None;
        }

        output
    }
}
