use rand::{RngExt, SeedableRng, rngs::SmallRng};
use serde::Deserialize;

use super::clock::ClockFrame;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scale {
    Minor,
    Major,
    Dorian,
    Phrygian,
    HarmonicMinor,
}

impl Scale {
    fn intervals(self) -> [u8; 7] {
        match self {
            Self::Minor => [0, 2, 3, 5, 7, 8, 10],
            Self::Major => [0, 2, 4, 5, 7, 9, 11],
            Self::Dorian => [0, 2, 3, 5, 7, 9, 10],
            Self::Phrygian => [0, 1, 3, 5, 7, 8, 10],
            Self::HarmonicMinor => [0, 2, 3, 5, 7, 8, 11],
        }
    }

    /// Convert a scale degree to semitones, extending through octaves.
    pub fn step(self, degree: u8) -> u8 {
        self.intervals()[usize::from(degree % 7)] + degree / 7 * 12
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub tonic: u8,
    pub scale: Scale,
}

impl Key {
    pub fn select(scales: &[Scale], seed: u64) -> Self {
        assert!(!scales.is_empty());

        let mut random = SmallRng::seed_from_u64(seed);

        Self {
            tonic: random.random_range(0..12),
            scale: scales[random.random_range(0..scales.len())],
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HarmonyParameters {
    pub pace: f32,
    pub movement: f32,
    pub tension: f32,
    pub evolve: f32,
    pub breath: f32,
    pub gravity: f32,
}

impl HarmonyParameters {
    pub(crate) fn continuous(self) -> [(&'static str, f32); 6] {
        [
            ("pace", self.pace),
            ("movement", self.movement),
            ("tension", self.tension),
            ("evolve", self.evolve),
            ("breath", self.breath),
            ("gravity", self.gravity),
        ]
    }

    pub(crate) fn interpolate(self, other: Self, amount: f32) -> Self {
        let lerp = |a: f32, b: f32| a + (b - a) * amount;

        Self {
            pace: lerp(self.pace, other.pace),
            movement: lerp(self.movement, other.movement),
            tension: lerp(self.tension, other.tension),
            evolve: lerp(self.evolve, other.evolve),
            breath: lerp(self.breath, other.breath),
            gravity: lerp(self.gravity, other.gravity),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Palette {
    Minor,
    Suspended,
    Hollow,
    Luminous,
}

impl Palette {
    fn weights(self) -> [f32; 5] {
        match self {
            Self::Minor => [0.48, 0.30, 0.06, 0.14, 0.02],
            Self::Suspended => [0.10, 0.20, 0.05, 0.62, 0.03],
            Self::Hollow => [0.08, 0.45, 0.35, 0.12, 0.0],
            Self::Luminous => [0.45, 0.45, 0.02, 0.08, 0.0],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HarmonyIdentity {
    pub key: Key,
    pub register: u8,
    pub palette: Palette,
}

#[derive(Clone, Copy)]
enum Shape {
    Triad,
    Open,
    Power,
    Suspended,
    Cluster,
    DenseCluster,
}

impl Shape {
    const ALL: [Self; 5] = [
        Self::Triad,
        Self::Open,
        Self::Power,
        Self::Suspended,
        Self::Cluster,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    notes: [u8; 6],
    len: usize,
}

impl Chord {
    pub fn notes(&self) -> &[u8] {
        &self.notes[..self.len]
    }

    fn voiced(key: Key, degree: u8, register: u8, shape: Shape, previous: Option<Self>) -> Self {
        // Whole-shape octave shifts preserve the lowest chord tone and spacing.
        let root = 24 + register * 12 + key.tonic + key.scale.step(degree);
        let interval = |offset| key.scale.step(degree + offset) - key.scale.step(degree);

        // Every shape uses scale degrees, including suspended and clustered voicings.
        let (intervals, len) = match shape {
            Shape::Triad => ([0, interval(2), interval(4), 0, 0, 0], 3),
            Shape::Open => ([0, interval(4), interval(2) + 12, 24, 0, 0], 4),
            Shape::Power => ([0, interval(4), 12, 0, 0, 0], 3),
            Shape::Suspended => ([0, interval(3), interval(4), 12, 0, 0], 4),
            Shape::Cluster => ([0, interval(1), interval(2), interval(4), 12, 0], 5),
            // Adjacent scale degrees create compressed seconds and tritones without changing key.
            Shape::DenseCluster => (
                [
                    0,
                    interval(1),
                    interval(2),
                    interval(3),
                    interval(4),
                    interval(5),
                ],
                6,
            ),
        };

        let mut chord = Self { notes: [0; 6], len };
        for (note, interval) in chord.notes.iter_mut().zip(intervals).take(len) {
            *note = root + interval;
        }

        let Some(previous) = previous else {
            return chord;
        };

        let mut best = chord;
        let mut best_score = i32::MAX;

        for shift in [-12_i16, 0, 12] {
            let mut candidate = chord;

            if chord
                .notes()
                .iter()
                .any(|note| !(24..=127).contains(&(i16::from(*note) + shift)))
            {
                continue;
            }

            for note in &mut candidate.notes[..len] {
                *note = (i16::from(*note) + shift) as u8;
            }

            // Prefer small pitch movements; reward each common pitch by six semitones.
            let score: i32 = candidate
                .notes()
                .iter()
                .enumerate()
                .map(|(index, note)| {
                    let prior = previous.notes()[index.min(previous.len - 1)];
                    i32::from(note.abs_diff(prior))
                        - if previous.notes().contains(note) {
                            6
                        } else {
                            0
                        }
                })
                .sum();

            if score < best_score {
                best = candidate;
                best_score = score;
            }
        }

        best
    }
}

#[derive(Clone, Copy, Default)]
struct Cell {
    degree: u8,
    breath: f32,
}

pub struct Harmony {
    key: Key,
    register: u8,
    random: SmallRng,
    cells: [Cell; 8],
    index: usize,
    next_step: u64,
    current: Option<Chord>,
    shape: Shape,
    phrases: u32,
    requested: Option<HarmonyIdentity>,
    palette: Option<Palette>,
    regenerate: bool,
}

impl Harmony {
    pub fn new(key: Key, register: u8, seed: u64, parameters: HarmonyParameters) -> Self {
        let mut harmony = Self {
            key,
            register,
            random: SmallRng::seed_from_u64(seed),
            cells: [Cell::default(); 8],
            index: 0,
            next_step: 0,
            current: None,
            shape: Shape::Triad,
            phrases: 0,
            requested: None,
            palette: None,
            regenerate: false,
        };

        // The first cell always returns to the tonic.
        harmony.cells[0].breath = harmony.random.random();

        for index in 1..8 {
            harmony.cells[index] = harmony.cell(harmony.cells[index - 1].degree, parameters, 0);
        }

        harmony
    }

    pub fn request_identity(&mut self, identity: HarmonyIdentity, regenerate: bool) {
        self.requested = Some(identity);
        self.regenerate |= regenerate;
    }

    pub fn key(&self) -> Key {
        self.key
    }

    pub fn current(&self) -> Option<Chord> {
        self.current
    }

    pub fn tick(
        &mut self,
        clock: ClockFrame,
        p: HarmonyParameters,
        weights: [f32; 6],
    ) -> Option<Chord> {
        if !clock.started || clock.step < self.next_step {
            return None;
        }

        if let Some(identity) = self.requested {
            self.key = identity.key;
            self.register = identity.register;
        }

        if self.regenerate {
            self.index = 0;
            self.cells[0].breath = self.random.random();
            for index in 1..8 {
                self.cells[index] = self.cell(self.cells[index - 1].degree, p, 0);
            }
            self.regenerate = false;
        }

        if self.index == 0 {
            let requested_palette = self.requested.map(|identity| identity.palette);
            let palette_changed = requested_palette != self.palette;
            self.palette = requested_palette;
            let mood = choose(&mut self.random, weights);

            if self.phrases > 0 {
                for index in 1..8 {
                    if self.random.random::<f32>() < p.evolve * 0.65 {
                        self.cells[index] =
                            self.cell(self.cells[index - 1].degree, p, [0, 2, 3, 1, 0, 1][mood]);
                    }
                }
            }

            // Keep a voicing character for at least two phrases, then favor continuity.
            if palette_changed
                || self.phrases == 0
                || (self.phrases.is_multiple_of(2) && self.random.random_bool(0.3))
            {
                let palette = [
                    [0.42, 0.26, 0.03, 0.26, 0.01],
                    [0.12, 0.18, 0.12, 0.50, 0.05],
                    [0.10, 0.04, 0.30, 0.15, 0.36],
                    [0.28, 0.48, 0.04, 0.20, 0.0],
                    [0.12, 0.48, 0.06, 0.34, 0.0],
                    [0.30, 0.47, 0.05, 0.18, 0.0],
                ][mood];

                let weights = if let Some(identity) = self.palette {
                    let identity = identity.weights();
                    // Identity contributes three quarters of the voicing preference.
                    std::array::from_fn(|index| palette[index] * 0.25 + identity[index] * 0.75)
                } else {
                    palette
                };

                self.shape = Shape::ALL[choose(&mut self.random, weights)];
            }

            self.phrases = self.phrases.wrapping_add(1);
        }

        let cell = self.cells[self.index];
        // Extreme tension can select a dense cluster at each chord boundary,
        // independent of the slower identity palette decisions.
        let tension = ((p.tension - 0.78) / 0.22).clamp(0.0, 1.0);
        let probability = tension * tension * (3.0 - 2.0 * tension);
        let shape = if probability > 0.0 && self.random.random::<f32>() < probability {
            Shape::DenseCluster
        } else {
            self.shape
        };
        let chord = if matches!(shape, Shape::DenseCluster) {
            // Extreme tension moves between unstable roots and jumps into a brighter register.
            let degree = self.unstable_degree(cell.degree);
            Chord::voiced(self.key, degree, (self.register + 1).min(3), shape, None)
        } else {
            Chord::voiced(self.key, cell.degree, self.register, shape, self.current)
        };

        // Pace selects 1–16 beats; stored breath varies the length at chord boundaries.
        let beats = [1.0, 2.0, 4.0, 8.0, 16.0][(p.pace * 4.0).round() as usize];
        let factor = if cell.breath < 0.25 {
            0.5
        } else if cell.breath > 0.75 {
            1.5
        } else {
            1.0
        };

        let duration = (beats * 4.0 * (factor + (1.0 - factor) * p.breath))
            .round()
            .max(1.0) as u64;

        self.next_step = clock.step + duration;
        self.index = (self.index + 1) % self.cells.len();
        self.current = Some(chord);

        Some(chord)
    }

    fn unstable_degree(&mut self, fallback: u8) -> u8 {
        let Some(previous) = self.current else {
            return fallback;
        };

        let root = previous.notes()[0] % 12;
        let distance = |degree: u8| {
            let pitch = (self.key.tonic + self.key.scale.step(degree)) % 12;
            let interval = root.abs_diff(pitch);

            interval.min(12 - interval)
        };

        // Semitone and tritone root changes create urgency while staying in the session scale.
        // The fallback avoids repeated roots in scales where those intervals are unavailable.
        let mut degrees = [0; 7];
        let mut count = 0;
        for degree in 0..7 {
            if matches!(distance(degree), 1 | 6) {
                degrees[count] = degree;
                count += 1;
            }
        }

        if count == 0 {
            for degree in 0..7 {
                if distance(degree) > 0 {
                    degrees[count] = degree;
                    count += 1;
                }
            }
        }

        degrees[self.random.random_range(0..count)]
    }

    fn cell(&mut self, previous: u8, p: HarmonyParameters, mood: usize) -> Cell {
        // Progression moods favor different movements between scale degrees.
        let choices = [
            [0, 1, 6, 2, 5, 3, 4],
            [0, 3, 5, 4, 2, 1, 6],
            [0, 6, 1, 5, 2, 4, 3],
            [0, 1, 4, 6, 3, 2, 5],
        ][mood];

        // Movement and tension expand the choice from three to seven intervals.
        let reach = 3 + ((p.movement + p.tension * 0.25).min(1.0) * 4.0).round() as usize;
        // Gravity can return directly to tonic instead of taking a relative step.
        let degree = if self.random.random::<f32>() < p.gravity * 0.32 {
            0
        } else {
            (previous + choices[self.random.random_range(0..reach)]) % 7
        };

        Cell {
            degree,
            breath: self.random.random(),
        }
    }
}

fn choose<const N: usize>(random: &mut SmallRng, weights: [f32; N]) -> usize {
    let mut pick = random.random::<f32>() * weights.iter().sum::<f32>();

    for (index, weight) in weights.into_iter().enumerate() {
        pick -= weight;

        if pick < 0.0 {
            return index;
        }
    }

    weights
        .iter()
        .rposition(|weight| *weight > 0.0)
        .unwrap_or(0)
}
