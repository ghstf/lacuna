use crate::notes::NoteMessage;

use super::harmony::Chord;

// A stable identity lets chord changes retune the sounding bass note.
const ID: u16 = 128;

/// Independent eight-cell articulation, following the current chord even during rests.
pub struct BassFollower {
    rate: f32,
    cell: usize,
    remaining: u32,
    gate: u32,
    sounding: Option<u8>,
    pitch: Option<u8>,
    pulsing: bool,
    velocity: f32,
}

impl BassFollower {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            rate: sample_rate as f32,
            cell: 0,
            remaining: 0,
            gate: 0,
            sounding: None,
            pitch: None,
            pulsing: false,
            velocity: 0.78,
        }
    }

    pub fn set_chord(&mut self, chord: Chord) {
        self.pitch = Some(bass_pitch(chord));
    }

    pub fn tick(&mut self, activity: f32) -> Option<NoteMessage> {
        let Some(pitch) = self.pitch else {
            return self.stop();
        };

        let pulsing = activity > 0.0001;

        if self.pulsing != pulsing {
            self.pulsing = pulsing;
            self.cell = 0;
            self.remaining = 0;
            self.gate = 0;
        }

        if !pulsing {
            return self.set_note(Some(pitch), 0.78);
        }

        if self.remaining == 0 {
            // Duration factors, density ranks and accents form a repeating phrase.
            // Ranks above one deliberately remain rests at maximum activity.
            let durations = [1.0, 0.5, 1.5, 0.75, 1.25, 0.5, 1.0, 1.5];
            let ranks = [-1.0, 0.25, 1.1, 0.45, -1.0, 0.65, 0.3, 1.1];
            let accents = [1.0, 0.35, 0.6, 0.75, 0.9, 0.28, 0.6, 0.45];

            let cell = self.cell;
            self.cell = (cell + 1) % durations.len();

            // Activity shortens the base cell from 2.2 to 0.3 seconds.
            let duration = (self.rate * (2.2 - 1.9 * activity) * durations[cell]).round() as u32;
            self.remaining = duration.max(1);

            // A triggered cell holds its note for 60% of its duration.
            self.gate = if ranks[cell] <= activity {
                (duration as f32 * 0.6) as u32
            } else {
                0
            };

            self.velocity = 0.78 * accents[cell];
        }

        let note = if self.gate > 0 { Some(pitch) } else { None };
        self.remaining = self.remaining.saturating_sub(1);
        self.gate = self.gate.saturating_sub(1);

        self.set_note(note, self.velocity)
    }

    pub fn stop(&mut self) -> Option<NoteMessage> {
        self.remaining = 0;
        self.gate = 0;
        self.cell = 0;

        self.set_note(None, 0.0)
    }

    fn set_note(&mut self, note: Option<u8>, velocity: f32) -> Option<NoteMessage> {
        if self.sounding == note {
            return None;
        }

        self.sounding = note;

        Some(match note {
            Some(note) => NoteMessage::On {
                id: ID,
                note,
                velocity,
            },
            None => NoteMessage::Off { id: ID },
        })
    }
}

pub fn bass_pitch(chord: Chord) -> u8 {
    let root = chord.notes()[0];

    // Fold the root down into the bass register, MIDI 16–35.
    let mut low = i16::from(root) - 24;

    while low < 16 {
        low += 12;
    }

    while low > 35 {
        low -= 12;
    }

    // Favor a real chord tone nearest six semitones above the root, not a fixed fifth.
    let interval = chord
        .notes()
        .iter()
        .skip(1)
        .map(|note| (note - root) % 12)
        .filter(|interval| *interval > 0)
        .min_by_key(|interval| (interval.abs_diff(6), std::cmp::Reverse(*interval)))
        .unwrap_or(0);

    low as u8 + interval
}
