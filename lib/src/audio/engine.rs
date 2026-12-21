use triple_buffer::{Output, triple_buffer};

use crate::{
    config::Config,
    effects::reverb::Reverb,
    music::ensemble::{Ensemble, PadChange},
    notes::NoteMessage,
    performance::sound::SoundTargets,
    voices::{
        bass::Bass, bell::Bell, noise::Noise, pad::Pad, percussion::Percussion, strings::Strings,
    },
};

use super::{
    Controls, PerformanceControls,
    master::Master,
    mixer::{InstrumentFrames, Mixer},
};

pub const BLOCK_SIZE: usize = 128;

/// Owns prepared synthesis and musical state on the audio thread.
pub struct Engine {
    bass: Bass,
    pad: Pad,
    pad_reverb: Reverb,
    noise: Noise,
    bell: Bell,
    percussion: Percussion,
    strings: Strings,
    ensemble: Ensemble,
    mixer: Mixer,
    master: Master,
    pattern_revision: u32,
    targets: Output<SoundTargets>,
}

impl Engine {
    pub fn new(sample_rate: u32, config: Config, seed: u32) -> (Self, PerformanceControls) {
        let initial = SoundTargets::new(&config);
        let (input, output) = triple_buffer(&initial);
        let seed64 = u64::from(seed);

        let engine = Self {
            bass: Bass::new(sample_rate, config.bass.parameters, config.bass.distortion),
            pad: Pad::new(sample_rate, config.pad.parameters, seed64 ^ 0x7061_6400),
            pad_reverb: Reverb::new(sample_rate, config.pad.reverb),
            noise: Noise::new(sample_rate, config.noise, seed64 ^ 0x6e6f_6973),
            bell: Bell::new(sample_rate, config.bell),
            percussion: Percussion::new(sample_rate, config.percussion, seed),
            strings: Strings::new(sample_rate, config.strings.targets(), seed64 ^ 0x7374_7267),
            ensemble: Ensemble::new(sample_rate, &config.music, seed64),
            mixer: Mixer::new(sample_rate, config.master),
            master: Master::new(sample_rate),
            pattern_revision: 0,
            targets: output,
        };

        (engine, PerformanceControls(input))
    }

    /// Accept any frame count, updating performance targets at bounded block boundaries.
    pub fn render(&mut self, controls: &Controls, frames: &mut [[f32; 2]]) {
        for block in frames.chunks_mut(BLOCK_SIZE) {
            if !controls.playing() {
                block.fill([0.0; 2]);
                continue;
            }

            let targets = *self.targets.read();
            self.ensemble.set_identity(&targets);
            self.bass.set_timbre(targets.bass);
            self.bass.set_motion(targets.bass_motion);
            self.percussion.set_parameters(targets.percussion);
            self.pad.set_parameters(targets.pad);
            self.strings.set_targets(targets.strings);
            self.noise.set_targets(targets.noise);
            self.bell.set_targets(targets.bell);

            let revision = controls.pattern_revision();

            if revision != self.pattern_revision {
                self.percussion.regenerate();
                self.pattern_revision = revision;
            }

            let percussion_enabled = controls.percussion_enabled();
            let pad_enabled = controls.pad_enabled();
            let bass_enabled = controls.bass_follow_enabled();
            let strings_enabled = controls.strings_enabled();
            let noise_enabled = controls.noise_enabled();
            let bell_enabled = controls.bell_enabled();

            for frame in block {
                let music = self.ensemble.tick(
                    &targets,
                    pad_enabled,
                    bass_enabled,
                    strings_enabled,
                    bell_enabled,
                );

                if let Some(change) = music.pad {
                    // Release before triggering the next chord so old pitches can fade independently.
                    self.pad.note(NoteMessage::AllOff);

                    if let PadChange::Play(chord) = change {
                        for (index, &note) in chord.notes().iter().enumerate() {
                            self.pad.note(NoteMessage::On {
                                id: index as u16,
                                note,
                                velocity: 0.78,
                            });
                        }
                    }
                }

                if let Some(note) = music.bass {
                    self.bass.note(note);
                }

                for note in music.strings.into_iter().flatten() {
                    self.strings.note(note);
                }

                if let Some(note) = music.bell {
                    self.bell.strike(note.pitch, note.velocity);
                }

                let bass = self.bass.next_sample();
                let (drums, key) = self.percussion.sample(music.clock, percussion_enabled);
                let pad = self
                    .pad_reverb
                    .sample(self.pad.next_sample(), targets.pad_reverb);
                let strings = self.strings.next_sample();
                let noise = self.noise.next_sample(noise_enabled);
                let bell = self.bell.next_sample();
                let frames = InstrumentFrames {
                    bass,
                    pad,
                    strings,
                    noise,
                    bell,
                };
                let mixed = self.mixer.sample(frames, drums, key, targets.gains);

                *frame = self.master.sample(controls, mixed);
            }

            controls.publish_bars(self.ensemble.bars());
        }
    }
}
