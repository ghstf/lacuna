/// MIDI note 69 is A4 at 440 Hz; every twelve semitones double the frequency.
pub(crate) fn midi_to_hz(note: f32) -> f32 {
    440.0 * 2.0_f32.powf((note - 69.0) / 12.0)
}
