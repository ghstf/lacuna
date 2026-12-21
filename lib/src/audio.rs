use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};

use triple_buffer::{Input, Output, triple_buffer};

use crate::{
    config::Config,
    effects::compressor::Compressor,
    music::{
        bass::BassFollower,
        clock::Clock,
        harmony::{Harmony, Key},
    },
    notes::NoteMessage,
    performance::sound::SoundTargets,
    voices::{bass::Bass, pad::Pad, percussion::Percussion},
};

/// Main-thread producer of complete performance snapshots.
pub struct PerformanceControls(Input<SoundTargets>);

impl PerformanceControls {
    pub fn publish(&mut self, targets: SoundTargets) {
        self.0.write(targets);
    }
}

pub const BLOCK_SIZE: usize = 128;

pub const TRACE_FRAMES: usize = 256;

/// Shared by the application and audio callback. All accesses are lock-free.
pub struct Controls {
    volume: AtomicU32,
    muted: AtomicBool,
    audition_notes: [AtomicU64; 2],
    percussion_enabled: AtomicBool,
    pad_enabled: AtomicBool,
    bass_follow_enabled: AtomicBool,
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
            audition_notes: std::array::from_fn(|_| AtomicU64::new(0)),
            percussion_enabled: AtomicBool::new(false),
            pad_enabled: AtomicBool::new(false),
            bass_follow_enabled: AtomicBool::new(false),
            pattern_revision: AtomicU32::new(0),
            bars: AtomicU64::new(0),
            trace: std::array::from_fn(|_| AtomicU64::new(0)),
            cursor: AtomicUsize::new(0),
        }
    }
}

impl Controls {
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

    pub fn new_percussion_pattern(&self) {
        self.pattern_revision.fetch_add(1, Ordering::Relaxed);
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
    pad: Pad,
    harmony: Harmony,
    bass_follower: BassFollower,
    pad_playing: bool,
    percussion: Percussion,
    clock: Clock,
    compressor: Compressor,
    pattern_revision: u32,
    targets: Output<SoundTargets>,
    gains: [f32; 3],
    gain_smoothing: f32,
    audition_notes: [u64; 2],
    sample_rate: f32,
    volume: f32,
    emergency_gain: f32,
    trace_stride: u8,
}

impl Engine {
    pub fn new(sample_rate: u32, config: Config, seed: u32) -> (Self, PerformanceControls) {
        let initial = SoundTargets::new(&config);
        let (input, output) = triple_buffer(&initial);

        // Separate seeded streams keep key, progression, and synthesis noise independent.
        let seed64 = u64::from(seed);
        let key = Key::select(&config.music.scales, seed64 ^ 0x6b65_7900);
        let engine = Self {
            bass: Bass::new(sample_rate, config.bass.parameters, config.bass.distortion),
            targets: output,
            gains: [1.0; 3],
            pad: Pad::new(sample_rate, config.pad, seed64 ^ 0x7061_6400),
            harmony: Harmony::new(
                key,
                config.music.register,
                seed64 ^ 0x6861_726d,
                config.music.harmony,
            ),
            bass_follower: BassFollower::new(sample_rate),
            pad_playing: false,
            // Smooth final voice gains at the sample rate (about 2.3 ms at 48 kHz).
            gain_smoothing: (0.009 * 48_000.0 / sample_rate as f32).min(1.0),
            percussion: Percussion::new(sample_rate, config.percussion, seed),
            clock: Clock::new(sample_rate, config.music.tempo),
            compressor: Compressor::new(sample_rate, config.master),
            pattern_revision: 0,
            audition_notes: [0; 2],
            sample_rate: sample_rate as f32,
            volume: 0.0,
            emergency_gain: 1.0,
            trace_stride: 0,
        };

        (engine, PerformanceControls(input))
    }

    /// Accept any frame count, updating audition state at bounded block boundaries.
    pub fn render(&mut self, controls: &Controls, frames: &mut [[f32; 2]]) {
        for block in frames.chunks_mut(BLOCK_SIZE) {
            self.sync_notes(controls);

            // Consume the latest complete target without waiting for the UI thread.
            let targets = *self.targets.read();
            self.bass.set_timbre(targets.bass);
            self.bass.set_motion(targets.bass_motion);
            self.percussion.set_parameters(targets.percussion);
            self.pad.set_parameters(targets.pad);

            let revision = controls.pattern_revision.load(Ordering::Relaxed);

            if revision != self.pattern_revision {
                self.percussion.regenerate();
                self.pattern_revision = revision;
            }

            let percussion_enabled = controls.percussion_enabled();
            let pad_enabled = controls.pad_enabled();
            let bass_enabled = controls.bass_follow_enabled();

            for frame in block {
                let clock = self.clock.tick();
                let chord_changed = self
                    .harmony
                    .tick(clock, targets.harmony, targets.harmony_weights)
                    .is_some();
                let chord = self.harmony.current();

                // Music is shared directly inside the callback; voices receive typed notes at sample boundaries.
                if self.pad_playing != pad_enabled || (pad_enabled && chord_changed) {
                    self.pad.note(NoteMessage::AllOff);

                    if pad_enabled && let Some(chord) = chord {
                        for (index, &note) in chord.notes().iter().enumerate() {
                            self.pad.note(NoteMessage::On {
                                id: index as u16,
                                note,
                                velocity: 0.78,
                            });
                        }
                    }

                    self.pad_playing = pad_enabled;
                }

                let bass_note = self.bass_follower.tick(
                    if bass_enabled { chord } else { None },
                    targets.bass_activity,
                );

                if let Some(note) = bass_note {
                    self.bass.note(note);
                }

                self.gains[0] += (targets.bass_gain - self.gains[0]) * self.gain_smoothing;
                self.gains[1] += (targets.percussion_gain - self.gains[1]) * self.gain_smoothing;
                self.gains[2] += (targets.pad_gain - self.gains[2]) * self.gain_smoothing;

                let bass = self.bass.next_sample() * self.gains[0];
                let (drums, key) = self.percussion.sample(clock, percussion_enabled);
                let drums = drums.map(|sample| sample * self.gains[1]);
                let key = key * self.gains[1];

                let pad = self.pad.next_sample();
                let instruments = pad.map(|channel| channel * self.gains[2] + bass);
                let mixed = self.compressor.sample(instruments, drums, key);

                *frame = self.master(controls, mixed);
            }

            controls
                .bars
                .store(self.clock.bars().to_bits(), Ordering::Relaxed);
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
