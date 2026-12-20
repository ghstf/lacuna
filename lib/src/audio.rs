use std::{
    f32::consts::TAU,
    sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering},
};

pub const TRACE_FRAMES: usize = 256;

/// Shared by the application and audio callback. All accesses are lock-free.
pub struct Controls {
    volume: AtomicU32,
    muted: AtomicBool,
    trace: [AtomicU64; TRACE_FRAMES],
    cursor: AtomicUsize,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            volume: AtomicU32::new(0.5_f32.to_bits()),
            muted: AtomicBool::new(false),
            trace: std::array::from_fn(|_| AtomicU64::new(0)),
            cursor: AtomicUsize::new(0),
        }
    }
}

impl Controls {
    pub fn set_volume(&self, volume: f32) {
        if volume.is_finite() {
            self.volume
                .store(volume.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        }
    }

    pub fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::Relaxed);
    }

    /// Oldest to newest, with each stereo frame read atomically.
    /// The callback may overwrite earlier frames while this snapshot is read.
    pub fn trace(&self) -> [[f32; 2]; TRACE_FRAMES] {
        let cursor = self.cursor.load(Ordering::Acquire);

        std::array::from_fn(|offset| {
            let bits = self.trace[(cursor + offset) % TRACE_FRAMES].load(Ordering::Relaxed);
            [
                f32::from_bits(bits as u32),
                f32::from_bits((bits >> 32) as u32),
            ]
        })
    }

    fn publish(&self, [left, right]: [f32; 2]) {
        let cursor = self.cursor.load(Ordering::Relaxed);
        let bits = u64::from(left.to_bits()) | (u64::from(right.to_bits()) << 32);

        self.trace[cursor].store(bits, Ordering::Relaxed);
        self.cursor
            .store((cursor + 1) % TRACE_FRAMES, Ordering::Release);
    }
}

/// Temporary stereo audition oscillator, owned exclusively by the audio callback.
pub struct Heartbeat {
    sample_rate: f32,
    phase: f32,
    volume: f32,
    emergency_gain: f32,
    trace_stride: u8,
}

impl Heartbeat {
    pub fn new(sample_rate: u32) -> Self {
        assert!(sample_rate > 0, "sample rate must be positive");

        Self {
            sample_rate: sample_rate as f32,
            phase: 0.0,
            volume: 0.0,
            emergency_gain: 1.0,
            trace_stride: 0,
        }
    }

    pub fn next_frame(&mut self, controls: &Controls) -> [f32; 2] {
        let volume = f32::from_bits(controls.volume.load(Ordering::Relaxed));

        self.volume += (volume - self.volume) * 0.002;

        let step = 1000.0 / self.sample_rate;
        let target = if controls.muted.load(Ordering::Relaxed) {
            0.0
        } else {
            1.0
        };

        self.emergency_gain += (target - self.emergency_gain).clamp(-step, step);

        let gain = 0.24 * self.volume;
        let frame = [self.phase.sin(), (self.phase + 0.35).sin()]
            .map(|sample| (sample * gain).clamp(-0.72, 0.72) * self.emergency_gain);

        self.phase = (self.phase + TAU * 110.0 / self.sample_rate) % TAU;

        if self.trace_stride == 0 {
            controls.publish(frame);
        }

        self.trace_stride = (self.trace_stride + 1) % 8;

        frame
    }
}
