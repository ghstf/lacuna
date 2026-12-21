use rand::{RngExt, SeedableRng, rngs::SmallRng};

use crate::music::clock::ClockFrame;

pub const STEPS: usize = 64;
pub const LANES: usize = 4;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Strike {
    pub velocity: f32,
    pub color: f32,
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Cell {
    rank: f32,
    velocity: f32,
    color: f32,
    delay: f32,
    burst: f32,
}

#[derive(Clone, Copy, Default)]
struct Scheduled {
    strike: Strike,
    due: f64,
    spacing: f64,
    remaining: u8,
}

pub struct Rhythm {
    cells: [[Cell; LANES]; STEPS],
    random: SmallRng,
    pending: [Scheduled; LANES],
    kick_pattern: u16,
}

fn anchor(step: usize, lane: usize) -> bool {
    // Four sixteenths per beat: kick on one, snare on three.
    matches!((step % 16, lane), (0, 0) | (8, 1))
}

impl Rhythm {
    pub fn new(seed: u32) -> Self {
        let mut rhythm = Self {
            cells: [[Cell::default(); LANES]; STEPS],
            random: SmallRng::seed_from_u64(u64::from(seed)),
            pending: [Scheduled::default(); LANES],
            kick_pattern: 0,
        };
        rhythm.regenerate();

        rhythm
    }

    fn cell(&mut self, step: usize, lane: usize) -> Cell {
        let anchored = anchor(step, lane);
        let beat = step % 16;

        // A repeated pocket carries the groove; density brings in its quieter notes.
        let motif = match lane {
            0 => self.kick_pattern & (1 << beat) != 0,
            1 => matches!(beat, 3 | 11 | 15),
            2 => beat.is_multiple_of(2),
            _ => step == STEPS - 2,
        };

        // Ranks reveal quieter hits as density rises; anchors always play.
        Cell {
            rank: if anchored {
                -1.0
            } else {
                match lane {
                    0 if motif => 0.16 + self.random.random::<f32>() * 0.30,
                    1 if motif => 0.62 + self.random.random::<f32>() * 0.42,
                    2 if motif => 0.08 + self.random.random::<f32>() * 0.30,
                    2 if step >= STEPS - 4 => 0.75 + self.random.random::<f32>() * 0.30,
                    3 if motif => 0.70 + self.random.random::<f32>() * 0.35,
                    _ => 2.0,
                }
            },
            velocity: if anchored {
                if lane == 0 { 0.9 } else { 0.70 }
            } else {
                let accent = match lane {
                    0 => 0.48,
                    1 => 0.16,
                    2 if beat.is_multiple_of(4) => 0.30,
                    2 => 0.19,
                    _ => 0.14,
                };
                accent + self.random.random::<f32>() * 0.16
            },
            color: self.random.random::<f32>(),
            delay: if anchored {
                0.0
            } else {
                // Late offbeat hats provide swing even with Fracture turned down.
                let swing = if lane == 2 && beat % 4 == 2 {
                    0.16
                } else {
                    0.0
                };
                swing + 0.01 + self.random.random::<f32>() * 0.04
            },
            burst: if lane == 2 && step >= STEPS - 4 {
                0.82 + self.random.random::<f32>() * 0.18
            } else {
                2.0
            },
        }
    }

    /// Already scheduled hits finish; the new phrase takes over at the next step.
    pub fn regenerate(&mut self) {
        let patterns = [
            (1 << 0) | (1 << 7) | (1 << 10),
            (1 << 0) | (1 << 6) | (1 << 11),
            (1 << 0) | (1 << 10) | (1 << 14),
            (1 << 0) | (1 << 7),
        ];

        self.kick_pattern = patterns[self.random.random_range(0..patterns.len())];

        for step in 0..STEPS {
            for lane in 0..LANES {
                self.cells[step][lane] = if step >= 16 && (lane < 2 || step < STEPS - 4) {
                    self.cells[step % 16][lane]
                } else {
                    self.cell(step, lane)
                };
            }
        }
    }

    fn evolve(&mut self, amount: f32) {
        if amount <= 0.0 {
            return;
        }

        for step in 0..STEPS {
            for lane in 0..LANES {
                if lane > 0 && !anchor(step, lane) && self.random.random::<f32>() < amount * 0.08 {
                    self.cells[step][lane] = self.cell(step, lane);
                }
            }
        }
    }

    pub fn tick(
        &mut self,
        clock: ClockFrame,
        density: f32,
        fracture: f32,
        evolve: f32,
    ) -> [Strike; LANES] {
        if clock.started {
            let step = (clock.step % STEPS as u64) as usize;
            if clock.step > 0 && step == 0 {
                self.evolve(evolve);
            }

            for (pending, cell) in self.pending.iter_mut().zip(self.cells[step]) {
                let hits = if fracture > cell.burst { 2 } else { 1 };
                let delay = cell.delay * (0.8 + fracture * 0.2);
                *pending = Scheduled {
                    strike: Strike {
                        velocity: cell.velocity,
                        color: cell.color,
                    },
                    due: f64::from(delay),
                    spacing: f64::from((1.0 - delay) * 0.85 / f32::from(hits)),
                    remaining: if cell.rank <= density { hits } else { 0 },
                };
            }
        }

        let mut output = [Strike::default(); LANES];

        for (strike, pending) in output.iter_mut().zip(&mut self.pending) {
            if pending.remaining > 0 && clock.phase >= pending.due {
                *strike = pending.strike;
                pending.remaining -= 1;
                pending.due += pending.spacing;
                pending.strike.velocity *= 0.76;
            }
        }

        output
    }
}
