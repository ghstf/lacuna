use rand::{RngExt, SeedableRng, rngs::SmallRng};

use super::{
    clock::ClockFrame,
    harmony::{Chord, Key},
};

const PHRASE_STEPS: u64 = 64;
const ONSETS: [u64; 5] = [6, 14, 26, 43, 54];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BellNote {
    pub pitch: u8,
    pub velocity: f32,
}

#[derive(Clone, Copy, Default)]
struct Cell {
    rank: f32,
    movement: i8,
    velocity: f32,
}

/// A sparse high-register phrase that adapts its pitches to the sounding harmony.
pub struct BellMelody {
    random: SmallRng,
    cells: [Cell; ONSETS.len()],
    previous: Option<u8>,
}

impl BellMelody {
    pub fn new(seed: u64) -> Self {
        let mut melody = Self {
            random: SmallRng::seed_from_u64(seed),
            cells: [Cell::default(); ONSETS.len()],
            previous: None,
        };
        melody.regenerate();

        melody
    }

    pub fn regenerate(&mut self) {
        for cell in &mut self.cells {
            *cell = Self::cell(&mut self.random);
        }
    }

    fn cell(random: &mut SmallRng) -> Cell {
        Cell {
            rank: random.random_range(0.10..0.95),
            movement: [-5, -3, -2, 2, 3, 5][random.random_range(0..6)],
            velocity: random.random_range(0.48..0.82),
        }
    }

    pub fn tick(
        &mut self,
        clock: ClockFrame,
        chord: Option<Chord>,
        key: Key,
        activity: f32,
    ) -> Option<BellNote> {
        if !clock.started {
            return None;
        }

        let step = clock.step % PHRASE_STEPS;
        if step == 0 && clock.step > 0 && self.random.random_bool(0.22) {
            // Occasionally vary one cell while keeping the rhythmic phrase recognizable.
            let index = self.random.random_range(0..self.cells.len());
            self.cells[index] = Self::cell(&mut self.random);
        }

        let index = ONSETS.iter().position(|onset| *onset == step)?;
        let cell = self.cells[index];
        if activity <= 0.0 || cell.rank > activity {
            return None;
        }

        let chord = chord?;
        let previous = self.previous.unwrap_or(81);
        let desired = (i16::from(previous) + i16::from(cell.movement)).clamp(76, 93) as u8;

        // Strong notes use chord tones; the lighter inner notes may pass through the scale.
        let chord_tone = index.is_multiple_of(2);
        let allowed = |pitch: u8| {
            if chord_tone {
                chord.notes().iter().any(|note| note % 12 == pitch % 12)
            } else {
                (0..7).any(|degree| (key.tonic + key.scale.step(degree)) % 12 == pitch % 12)
            }
        };
        let pitch = (76..=93)
            .filter(|pitch| *pitch != previous && allowed(*pitch))
            .min_by_key(|pitch| pitch.abs_diff(desired))?;
        self.previous = Some(pitch);

        Some(BellNote {
            pitch,
            velocity: cell.velocity,
        })
    }
}
