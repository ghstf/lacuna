use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};

use triple_buffer::Input;

use crate::performance::sound::SoundTargets;

/// Main-thread producer of complete performance snapshots.
pub struct PerformanceControls(pub(super) Input<SoundTargets>);

impl PerformanceControls {
    pub fn publish(&mut self, targets: SoundTargets) {
        self.0.write(targets);
    }
}

pub const TRACE_FRAMES: usize = 256;

/// Shared by the application and audio callback. All accesses are lock-free.
pub struct Controls {
    volume: AtomicU32,
    muted: AtomicBool,
    playing: AtomicBool,
    percussion_enabled: AtomicBool,
    pad_enabled: AtomicBool,
    bass_follow_enabled: AtomicBool,
    strings_enabled: AtomicBool,
    noise_enabled: AtomicBool,
    bell_enabled: AtomicBool,
    pattern_revision: AtomicU32,
    bars: AtomicU64,
    trace: [AtomicU64; TRACE_FRAMES],
    cursor: AtomicUsize,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            volume: AtomicU32::new(0.5_f32.to_bits()),
            muted: AtomicBool::new(false),
            playing: AtomicBool::new(true),
            percussion_enabled: AtomicBool::new(false),
            pad_enabled: AtomicBool::new(false),
            bass_follow_enabled: AtomicBool::new(false),
            strings_enabled: AtomicBool::new(false),
            noise_enabled: AtomicBool::new(false),
            bell_enabled: AtomicBool::new(false),
            pattern_revision: AtomicU32::new(0),
            bars: AtomicU64::new(0),
            trace: std::array::from_fn(|_| AtomicU64::new(0)),
            cursor: AtomicUsize::new(0),
        }
    }
}

impl Controls {
    pub(super) fn publish_bars(&self, bars: f64) {
        self.bars.store(bars.to_bits(), Ordering::Relaxed);
    }

    pub(super) fn pattern_revision(&self) -> u32 {
        self.pattern_revision.load(Ordering::Relaxed)
    }

    pub(super) fn volume(&self) -> f32 {
        f32::from_bits(self.volume.load(Ordering::Relaxed))
    }

    pub fn bars(&self) -> f64 {
        f64::from_bits(self.bars.load(Ordering::Relaxed))
    }

    pub fn percussion_enabled(&self) -> bool {
        self.percussion_enabled.load(Ordering::Relaxed)
    }

    pub fn set_percussion_enabled(&self, enabled: bool) {
        self.percussion_enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn pad_enabled(&self) -> bool {
        self.pad_enabled.load(Ordering::Relaxed)
    }

    pub fn set_pad_enabled(&self, enabled: bool) {
        self.pad_enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn bass_follow_enabled(&self) -> bool {
        self.bass_follow_enabled.load(Ordering::Relaxed)
    }

    pub fn set_bass_follow_enabled(&self, enabled: bool) {
        self.bass_follow_enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn strings_enabled(&self) -> bool {
        self.strings_enabled.load(Ordering::Relaxed)
    }

    pub fn set_strings_enabled(&self, enabled: bool) {
        self.strings_enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn noise_enabled(&self) -> bool {
        self.noise_enabled.load(Ordering::Relaxed)
    }

    pub fn set_noise_enabled(&self, enabled: bool) {
        self.noise_enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn bell_enabled(&self) -> bool {
        self.bell_enabled.load(Ordering::Relaxed)
    }

    pub fn set_bell_enabled(&self, enabled: bool) {
        self.bell_enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn new_percussion_pattern(&self) {
        self.pattern_revision.fetch_add(1, Ordering::Relaxed);
    }

    pub fn playing(&self) -> bool {
        self.playing.load(Ordering::Acquire)
    }

    pub fn set_playing(&self, playing: bool) {
        self.playing.store(playing, Ordering::Release);
    }

    pub fn muted(&self) -> bool {
        self.muted.load(Ordering::Relaxed)
    }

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

    pub(super) fn publish(&self, [left, right]: [f32; 2]) {
        let cursor = self.cursor.load(Ordering::Relaxed);

        // Pack both channels into one atomic word to avoid a torn stereo frame.
        let bits = u64::from(left.to_bits()) | (u64::from(right.to_bits()) << 32);

        self.trace[cursor].store(bits, Ordering::Relaxed);
        self.cursor
            .store((cursor + 1) % TRACE_FRAMES, Ordering::Release);
    }
}
