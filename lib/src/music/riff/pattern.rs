use rand::{RngExt, SeedableRng, rngs::SmallRng};

pub(super) const STEPS: usize = 64;

#[derive(Clone, Copy, Default)]
pub(super) struct Cell {
    pub(super) rank: f32,
    pub(super) voice: u8,
    pub(super) ghost: bool,
    pub(super) velocity: f32,
    pub(super) burst: f32,
}

pub(super) struct Pattern {
    pub(super) cells: [Cell; STEPS],
    random: SmallRng,
    grouping: usize,
}

impl Pattern {
    pub(super) fn new(seed: u64) -> Self {
        let mut pattern = Self {
            cells: [Cell::default(); STEPS],
            random: SmallRng::seed_from_u64(seed),
            grouping: 0,
        };
        pattern.regenerate();

        pattern
    }

    fn cell(&mut self, step: usize) -> Cell {
        let groups = [[0, 3, 6, 8, 11], [0, 5, 8, 11, 14], [0, 3, 7, 10, 13]];
        let anchor = step == 0 || step == 32;
        let accent = anchor || groups[self.grouping].contains(&(step % 16));
        let ghost = !accent && (matches!(step % 16, 2 | 10) || self.random.random_bool(0.35));

        Cell {
            // Half-phrase downbeats always sound; lower ranks emerge first as density grows.
            rank: if anchor {
                -1.0
            } else if accent {
                0.12
            } else if ghost {
                0.24
            } else {
                self.random.random_range(0.4..1.5)
            },
            voice: if anchor {
                0
            } else {
                self.random.random_range(0..8)
            },
            ghost,
            velocity: if accent {
                self.random.random_range(0.78..0.98)
            } else if ghost {
                self.random.random_range(0.12..0.24)
            } else {
                self.random.random_range(0.4..0.6)
            },
            burst: if anchor || ghost {
                2.0
            } else {
                self.random.random_range(0.2..1.0)
            },
        }
    }

    pub(super) fn regenerate(&mut self) {
        self.grouping = self.random.random_range(0..3);

        for step in 0..STEPS {
            self.cells[step] = self.cell(step);
        }
    }

    pub(super) fn mutate(&mut self, amount: f32) {
        if amount <= 0.0 {
            return;
        }

        // At full evolution, replace 30% of nonanchor cells per phrase.
        for step in 1..STEPS {
            if step != 32 && self.random.random::<f32>() < amount * 0.3 {
                self.cells[step] = self.cell(step);
            }
        }
    }
}
