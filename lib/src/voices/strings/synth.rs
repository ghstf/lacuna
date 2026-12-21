use crate::{
    dsp::{
        filter::{OnePole, low_pass_coefficient},
        smoothing::approach,
    },
    notes::NoteMessage,
};

use super::{StringParameters, body::Resonance, voice::Voice};

const POLYPHONY: usize = 32;
const PENDING_CAPACITY: usize = 512;

#[derive(Clone, Copy)]
struct PendingPluck {
    at: u64,
    message: NoteMessage,
}

pub(super) struct Synth {
    rate: f32,
    voices: [Voice; POLYPHONY],
    current: StringParameters,
    target: StringParameters,
    pending: Vec<PendingPluck>,
    clock: u64,
    body: [Resonance; 2],
    dc: OnePole,
    mix_gain: f32,
    mix_smoothing: f32,
}

impl Synth {
    pub(super) fn new(sample_rate: u32, parameters: StringParameters, seed: u64) -> Self {
        let rate = sample_rate as f32;

        Self {
            rate,
            voices: std::array::from_fn(|index| {
                Voice::new(rate, seed.wrapping_add(index as u64 * 127))
            }),
            current: parameters,
            target: parameters,
            pending: Vec::with_capacity(PENDING_CAPACITY),
            clock: 0,
            body: [Resonance::new(rate, 180.0), Resonance::new(rate, 510.0)],
            dc: OnePole::default(),
            mix_gain: 1.0,
            mix_smoothing: 1.0 - (-1000.0 / rate).exp(),
        }
    }

    pub(super) fn set_parameters(&mut self, parameters: StringParameters) {
        self.target = parameters;
    }

    pub(super) fn notes(&mut self, messages: &[NoteMessage]) {
        // Snapshot strum at note onset; the maximum gap is 40 ms per adjacent pitch.
        let gap = (self.target.strum * self.rate * 0.04).round() as u64;

        for (index, &message) in messages.iter().enumerate() {
            match message {
                NoteMessage::On { id, note, velocity }
                    if velocity.is_finite() && velocity > 0.0 =>
                {
                    self.cancel(id);

                    let rank = messages.iter().enumerate().filter(|(other, event)| {
                        matches!(event, NoteMessage::On { note: pitch, velocity, .. } if velocity.is_finite() && *velocity > 0.0 && (*pitch, *other) < (note, index))
                    }).count() as u64;

                    let at = self.clock + rank * gap;
                    if self.pending.len() == PENDING_CAPACITY {
                        self.pending.clear();
                        self.event(NoteMessage::AllOff);
                    } else {
                        self.pending.push(PendingPluck { at, message });
                    }
                }
                NoteMessage::On { id, .. } | NoteMessage::Off { id } => {
                    self.cancel(id);
                    self.event(message);
                }
                NoteMessage::AllOff => {
                    self.pending.clear();
                    self.event(message);
                }
            }
        }
    }

    fn cancel(&mut self, id: u16) {
        self.pending.retain(
            |pluck| !matches!(pluck.message, NoteMessage::On { id: pending, .. } if pending == id),
        );
    }

    fn event(&mut self, message: NoteMessage) {
        match message {
            NoteMessage::On { id, note, velocity } if velocity.is_finite() && velocity > 0.0 => {
                let index = self
                    .voices
                    .iter()
                    .position(|voice| voice.id == Some(id))
                    .or_else(|| self.voices.iter().position(|voice| voice.id.is_none()))
                    .unwrap_or_else(|| {
                        self.voices
                            .iter()
                            .enumerate()
                            .max_by_key(|(_, voice)| voice.age)
                            .unwrap()
                            .0
                    });

                self.voices[index].pluck(id, note, velocity, self.rate);
            }
            NoteMessage::On { id, .. } | NoteMessage::Off { id } => {
                for voice in &mut self.voices {
                    if voice.id == Some(id) {
                        voice.released = true;
                    }
                }
            }
            NoteMessage::AllOff => {
                for voice in &mut self.voices {
                    voice.released = true;
                }
            }
        }
    }

    pub(super) fn sample(&mut self) -> f32 {
        let mut index = 0;

        while index < self.pending.len() {
            if self.pending[index].at <= self.clock {
                let pluck = self.pending.remove(index);
                self.event(pluck.message);
            } else {
                index += 1;
            }
        }
        self.clock += 1;

        self.current.timbre = self.current.timbre.interpolate(self.target.timbre, 0.002);
        approach(&mut self.current.level, self.target.level, 0.002);
        let p = self.current.timbre;

        // Material sets a 1.2–19.2 kHz damping cutoff; decay spans 0.12–10.8 seconds.
        let damping = low_pass_coefficient(
            self.rate,
            (1200.0 + p.material * 18_000.0).min(self.rate * 0.45),
        );
        let seconds = 0.12 * (p.decay * 4.5).exp();
        let dry: f32 = self
            .voices
            .iter_mut()
            .map(|voice| voice.sample(self.rate, p, damping, seconds))
            .sum();

        // Equal-power gain compensation begins above three active strings.
        let count = self
            .voices
            .iter()
            .filter(|voice| voice.id.is_some())
            .count()
            .max(3);
        approach(
            &mut self.mix_gain,
            (3.0 / count as f32).sqrt(),
            self.mix_smoothing,
        );
        let dry = dry * self.mix_gain * 0.8;
        let body: f32 = self
            .body
            .iter_mut()
            .map(|resonance| resonance.sample(dry))
            .sum();
        let shaped = dry + body * p.body * 2.0;
        let dc = self.dc.process(shaped, (30.0 / self.rate).min(1.0));

        ((shaped - dc) * self.current.level).clamp(-1.0, 1.0)
    }
}
