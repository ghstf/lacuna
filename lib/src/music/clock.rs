pub const STEPS_PER_BAR: u64 = 16;

/// Sample-timed position in a four-beat bar divided into sixteenths.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClockFrame {
    pub step: u64,
    pub phase: f64,
    pub started: bool,
}

pub struct Clock {
    frames: u64,
    steps_per_frame: f64,
    previous_step: Option<u64>,
}

impl Clock {
    pub fn new(sample_rate: u32, bpm: f32) -> Self {
        Self {
            frames: 0,
            // Four sixteenth notes per beat, sixty seconds per minute.
            steps_per_frame: f64::from(bpm) * 4.0 / (60.0 * f64::from(sample_rate)),
            previous_step: None,
        }
    }

    pub fn bars(&self) -> f64 {
        self.frames as f64 * self.steps_per_frame / STEPS_PER_BAR as f64
    }

    pub fn tick(&mut self) -> ClockFrame {
        // Derive position from the sample count to avoid accumulating rounding error.
        let position = self.frames as f64 * self.steps_per_frame;
        let step = position as u64;
        let started = self.previous_step != Some(step);

        self.previous_step = Some(step);
        self.frames += 1;

        ClockFrame {
            step,
            phase: position.fract(),
            started,
        }
    }
}
