use serde::Deserialize;

use crate::notes::NoteMessage;

use super::{clock::ClockFrame, harmony::Chord};

mod pattern;

use pattern::{Cell, Pattern, STEPS};

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RiffParameters {
    pub density: f32,
    pub fracture: f32,
    pub ghosts: f32,
    pub evolve: f32,
    pub gate: f32,
    pub motion: f32,
}

impl RiffParameters {
    pub(crate) fn continuous(self) -> [(&'static str, f32); 6] {
        [
            ("density", self.density),
            ("fracture", self.fracture),
            ("ghosts", self.ghosts),
            ("evolve", self.evolve),
            ("gate", self.gate),
            ("motion", self.motion),
        ]
    }

    pub(crate) fn interpolate(self, target: Self, amount: f32) -> Self {
        let lerp = |from: f32, to: f32| from + (to - from) * amount;

        Self {
            density: lerp(self.density, target.density),
            fracture: lerp(self.fracture, target.fracture),
            ghosts: lerp(self.ghosts, target.ghosts),
            evolve: lerp(self.evolve, target.evolve),
            gate: lerp(self.gate, target.gate),
            motion: lerp(self.motion, target.motion),
        }
    }
}

#[derive(Clone, Copy)]
struct Burst {
    phase: f64,
    spacing: f64,
    remaining: u8,
    cell: Cell,
}

/// A remembered four-bar riff scheduled directly against the shared sample clock.
pub struct Riff {
    pattern: Pattern,
    chord: Option<Chord>,
    pending: Option<Burst>,
    release: Option<f64>,
    active: bool,
}

impl Riff {
    pub fn new(seed: u64) -> Self {
        Self {
            pattern: Pattern::new(seed),
            chord: None,
            pending: None,
            release: None,
            active: false,
        }
    }

    pub(crate) fn regenerate(&mut self) {
        self.pattern.regenerate();
    }

    /// At most a release followed by a new pluck can occur on one sample.
    pub fn tick(
        &mut self,
        clock: ClockFrame,
        chord_change: Option<Chord>,
        parameters: RiffParameters,
        enabled: bool,
    ) -> [Option<NoteMessage>; 2] {
        let mut events = [None; 2];
        let position = clock.step as f64 + clock.phase;

        if let Some(chord) = chord_change {
            self.chord = Some(chord);
            events[0] = self.release_note();
        }

        if !enabled {
            self.pending = None;
            events[0] = events[0].or(self.release_note());

            return events;
        }

        if clock.started {
            let step = (clock.step % STEPS as u64) as usize;

            if step == 0 && clock.step > 0 {
                self.pattern.mutate(parameters.evolve);
            }

            self.prepare(step, parameters);
        }

        if self.release.is_some_and(|deadline| position >= deadline) {
            events[0] = events[0].or(self.release_note());
        }

        if let (Some(mut burst), Some(chord)) = (self.pending, self.chord)
            && clock.phase >= burst.phase
        {
            events[0] = events[0].or(self.release_note());
            let voice = if f32::from(burst.cell.voice) / 8.0 < parameters.motion {
                usize::from(burst.cell.voice) % chord.notes().len()
            } else {
                0
            };
            let velocity = burst.cell.velocity
                * if burst.cell.ghost {
                    parameters.ghosts
                } else {
                    1.0
                };

            events[1] = Some(NoteMessage::On {
                id: 0,
                note: chord.notes()[voice],
                velocity,
            });
            self.active = true;

            // Ghosts are held for 12–27% of a subdivision; accented plucks last 18–83%.
            let gate = if burst.cell.ghost {
                0.12 + parameters.gate * 0.15
            } else {
                0.18 + parameters.gate * 0.65
            };
            self.release = Some(position + burst.spacing * f64::from(gate));
            burst.remaining -= 1;
            burst.phase += burst.spacing;
            self.pending = (burst.remaining > 0).then_some(burst);
        }

        events
    }

    fn prepare(&mut self, step: usize, parameters: RiffParameters) {
        let cell = self.pattern.cells[step];
        self.pending = None;

        if cell.rank > parameters.density || (cell.ghost && parameters.ghosts <= 0.0) {
            return;
        }

        let hits = if parameters.fracture > cell.burst {
            2 + u8::from(parameters.fracture > 0.8)
        } else {
            1
        };

        self.pending = Some(Burst {
            phase: 0.0,
            spacing: 1.0 / f64::from(hits),
            remaining: hits,
            cell,
        });
    }

    fn release_note(&mut self) -> Option<NoteMessage> {
        self.release = None;
        let was_active = std::mem::take(&mut self.active);

        was_active.then_some(NoteMessage::Off { id: 0 })
    }
}
