use crate::{config::MusicConfig, notes::NoteMessage, performance::sound::SoundTargets};

use super::{
    bass::BassFollower,
    bell::{BellMelody, BellNote},
    clock::{Clock, ClockFrame},
    harmony::{Chord, Harmony, Key},
    riff::Riff,
};

pub(crate) enum PadChange {
    Release,
    Play(Chord),
}

pub(crate) struct MusicalFrame {
    pub(crate) clock: ClockFrame,
    pub(crate) pad: Option<PadChange>,
    pub(crate) bass: Option<NoteMessage>,
    pub(crate) strings: [Option<NoteMessage>; 2],
    pub(crate) bell: Option<BellNote>,
}

/// Owns sample-timed harmony and articulation; voices receive their events from the engine.
pub(crate) struct Ensemble {
    clock: Clock,
    harmony: Harmony,
    bass: BassFollower,
    riff: Riff,
    bell: BellMelody,
    pad_playing: bool,
    revision: u32,
}

impl Ensemble {
    pub(crate) fn new(sample_rate: u32, config: &MusicConfig, seed: u64) -> Self {
        // Separate streams keep session key selection independent of chord generation.
        let key = Key::select(&config.scales, seed ^ 0x6b65_7900);

        Self {
            clock: Clock::new(sample_rate, config.tempo),
            harmony: Harmony::new(key, config.register, seed ^ 0x6861_726d, config.harmony),
            bass: BassFollower::new(sample_rate),
            riff: Riff::new(seed ^ 0x7269_6666),
            bell: BellMelody::new(seed ^ 0x6265_6c6c),
            pad_playing: false,
            revision: 0,
        }
    }

    pub(crate) fn bars(&self) -> f64 {
        self.clock.bars()
    }

    pub(crate) fn set_identity(&mut self, targets: &SoundTargets) {
        if let Some(identity) = targets.identity {
            let regenerate = self.revision != targets.identity_revision;
            self.harmony.request_identity(identity, regenerate);
            if regenerate {
                self.riff.regenerate();
                self.bell.regenerate();
                self.revision = targets.identity_revision;
            }
        }
    }

    pub(crate) fn tick(
        &mut self,
        targets: &SoundTargets,
        pad_enabled: bool,
        bass_enabled: bool,
        strings_enabled: bool,
        bell_enabled: bool,
    ) -> MusicalFrame {
        let clock = self.clock.tick();
        let changed = self
            .harmony
            .tick(clock, targets.harmony, targets.harmony_weights);

        if let Some(chord) = changed {
            self.bass.set_chord(chord);
        }

        let pad = if self.pad_playing != pad_enabled || (pad_enabled && changed.is_some()) {
            self.pad_playing = pad_enabled;

            if pad_enabled {
                self.harmony
                    .current()
                    .map(PadChange::Play)
                    .or(Some(PadChange::Release))
            } else {
                Some(PadChange::Release)
            }
        } else {
            None
        };

        let bass = if bass_enabled {
            self.bass.tick(targets.bass_activity)
        } else {
            self.bass.stop()
        };

        let strings = self
            .riff
            .tick(clock, changed, targets.riff, strings_enabled);

        let bell = self.bell.tick(
            clock,
            self.harmony.current(),
            self.harmony.key(),
            if bell_enabled {
                targets.bell_activity
            } else {
                0.0
            },
        );

        MusicalFrame {
            clock,
            pad,
            bass,
            strings,
            bell,
        }
    }
}
