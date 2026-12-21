pub mod compressor;
pub mod drive_reverb;
pub mod reverb;

pub trait Effect: Send {
    fn process(&mut self, frame: [f32; 2]) -> [f32; 2];
}

pub struct EffectChain {
    effects: Vec<Box<dyn Effect>>,
}

impl EffectChain {
    pub fn new(effects: Vec<Box<dyn Effect>>) -> Self {
        Self { effects }
    }

    pub fn process(&mut self, mut frame: [f32; 2]) -> [f32; 2] {
        for effect in &mut self.effects {
            frame = effect.process(frame);
        }

        frame
    }
}
