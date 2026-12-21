#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoteMessage {
    On { id: u16, note: u8, velocity: f32 },
    Off { id: u16 },
    AllOff,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeldNote {
    pub id: u16,
    pub note: u8,
    pub velocity: f32,
}

/// Stores overlapping pitches independently, with no allocation during playback.
pub struct HeldNotes {
    notes: [Option<HeldNote>; 128],
}

impl Default for HeldNotes {
    fn default() -> Self {
        Self { notes: [None; 128] }
    }
}

impl HeldNotes {
    pub fn apply(&mut self, message: NoteMessage) {
        match message {
            NoteMessage::On { id, note, velocity } if velocity.is_finite() && velocity > 0.0 => {
                let slot = self
                    .notes
                    .iter()
                    .position(|note| note.is_some_and(|note| note.id == id))
                    .or_else(|| self.notes.iter().position(Option::is_none));

                if let Some(slot) = slot {
                    self.notes[slot] = Some(HeldNote {
                        id,
                        note: note.min(127),
                        velocity: velocity.min(1.0),
                    });
                } else {
                    self.notes.fill(None);
                }
            }
            NoteMessage::Off { id } | NoteMessage::On { id, .. } => {
                for slot in &mut self.notes {
                    if slot.is_some_and(|note| note.id == id) {
                        *slot = None;
                    }
                }
            }
            NoteMessage::AllOff => self.notes.fill(None),
        }
    }

    pub fn lowest(&self) -> Option<HeldNote> {
        self.notes
            .iter()
            .flatten()
            .min_by_key(|note| note.note)
            .copied()
    }
}
