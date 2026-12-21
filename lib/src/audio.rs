use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};

use triple_buffer::{Input, Output, triple_buffer};

use crate::{
    config::Config,
    notes::NoteMessage,
    voices::bass::{Bass, timbre::BassTimbre},
};

/// Main-thread producer of complete bass timbre snapshots.
pub struct TimbreControls(Input<BassTimbre>);

impl TimbreControls {
    pub fn set_bass_timbre(&mut self, timbre: BassTimbre) {
        self.0.write(timbre);
    }
}

pub const BLOCK_SIZE: usize = 128;

pub const TRACE_FRAMES: usize = 256;

/// Shared by the application and audio callback. All accesses are lock-free.
pub struct Controls {
    volume: AtomicU32,
    muted: AtomicBool,
    audition_notes: [AtomicU64; 2],
    trace: [AtomicU64; TRACE_FRAMES],
    cursor: AtomicUsize,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            volume: AtomicU32::new(0.5_f32.to_bits()),
            muted: AtomicBool::new(false),
            audition_notes: std::array::from_fn(|_| AtomicU64::new(0)),
            trace: std::array::from_fn(|_| AtomicU64::new(0)),
            cursor: AtomicUsize::new(0),
        }
    }
}

impl Controls {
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

    /// Audition uses one held identity per MIDI pitch. The audio callback
    /// observes changes at block boundaries without a command queue.
    pub fn set_note(&self, note: u8, held: bool) {
        // Two 64-bit words cover all 128 MIDI pitches.
        let index = usize::from(note);

        if let Some(word) = self.audition_notes.get(index / 64) {
            let bit = 1_u64 << (index % 64);

            if held {
                word.fetch_or(bit, Ordering::Relaxed);
            } else {
                word.fetch_and(!bit, Ordering::Relaxed);
            }
        }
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

        // Pack both channels into one atomic word to avoid a torn stereo frame.
        let bits = u64::from(left.to_bits()) | (u64::from(right.to_bits()) << 32);

        self.trace[cursor].store(bits, Ordering::Relaxed);
        self.cursor
            .store((cursor + 1) % TRACE_FRAMES, Ordering::Release);
    }
}

/// Owns the prepared voice, its effects and master DSP on the audio thread.
pub struct Engine {
    bass: Bass,
    bass_timbre: Output<BassTimbre>,
    audition_notes: [u64; 2],
    sample_rate: f32,
    volume: f32,
    emergency_gain: f32,
    trace_stride: u8,
}

impl Engine {
    pub fn new(sample_rate: u32, config: Config) -> (Self, TimbreControls) {
        let initial = BassTimbre::new(config.bass.parameters, config.bass.distortion);
        let (input, output) = triple_buffer(&initial);

        let engine = Self {
            bass: Bass::new(sample_rate, config.bass.parameters, config.bass.distortion),
            bass_timbre: output,
            audition_notes: [0; 2],
            sample_rate: sample_rate as f32,
            volume: 0.0,
            emergency_gain: 1.0,
            trace_stride: 0,
        };

        (engine, TimbreControls(input))
    }

    /// Accept any frame count, updating audition state at bounded block boundaries.
    pub fn render(&mut self, controls: &Controls, frames: &mut [[f32; 2]]) {
        for block in frames.chunks_mut(BLOCK_SIZE) {
            self.sync_notes(controls);

            // Consume the latest complete target without waiting for the UI thread.
            self.bass.set_timbre(*self.bass_timbre.read());

            for frame in block {
                let sample = self.bass.next_sample();

                *frame = self.master(controls, [sample; 2]);
            }
        }
    }

    fn sync_notes(&mut self, controls: &Controls) {
        for (index, word) in controls.audition_notes.iter().enumerate() {
            let current = word.load(Ordering::Relaxed);

            // XOR identifies only pitches whose held state changed this block.
            let mut changed = current ^ self.audition_notes[index];
            self.audition_notes[index] = current;

            while changed != 0 {
                let bit = changed.trailing_zeros();
                let note = (index * 64 + bit as usize) as u8;
                let id = u16::from(note);

                let message = if current & (1_u64 << bit) != 0 {
                    NoteMessage::On {
                        id,
                        note,
                        velocity: 1.0,
                    }
                } else {
                    NoteMessage::Off { id }
                };

                self.bass.note(message);

                // Clear the lowest set bit and continue with the next changed pitch.
                changed &= changed - 1;
            }
        }
    }

    fn master(&mut self, controls: &Controls, input: [f32; 2]) -> [f32; 2] {
        let volume = f32::from_bits(controls.volume.load(Ordering::Relaxed));

        // Apply per-sample volume smoothing (roughly 10 ms at 48 kHz)
        // to avoid clicks when the volume control moves.
        self.volume += (volume - self.volume) * 0.002;

        let target = if controls.muted.load(Ordering::Relaxed) {
            0.0
        } else {
            1.0
        };

        // Emergency mute ramps linearly over one millisecond, independent of volume.
        let step = 1000.0 / self.sample_rate;
        self.emergency_gain += (target - self.emergency_gain).clamp(-step, step);

        // Guard non-finite DSP output and retain the reference's 72% master ceiling.
        let frame = input.map(|sample| {
            if sample.is_finite() {
                (sample * self.volume).clamp(-0.72, 0.72) * self.emergency_gain
            } else {
                0.0
            }
        });

        // Decimate by eight for the scope, publishing the final audible output.
        if self.trace_stride == 0 {
            controls.publish(frame);
        }

        self.trace_stride = (self.trace_stride + 1) % 8;

        frame
    }
}
