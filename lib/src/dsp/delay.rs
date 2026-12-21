pub(crate) struct Delay {
    samples: Vec<f32>,
    cursor: usize,
}

impl Delay {
    pub(crate) fn new(size: usize) -> Self {
        Self {
            samples: vec![0.0; size.max(2)],
            cursor: 0,
        }
    }

    pub(crate) fn clear(&mut self) {
        self.samples.fill(0.0);
        self.cursor = 0;
    }

    pub(crate) fn next(&self) -> f32 {
        self.samples[self.cursor]
    }

    pub(crate) fn push(&mut self, input: f32) {
        self.samples[self.cursor] = input;
        self.cursor += 1;

        if self.cursor == self.samples.len() {
            self.cursor = 0;
        }
    }

    /// Read a fractional delay with linear interpolation between adjacent samples.
    pub(crate) fn tap(&self, delay: f32) -> f32 {
        let position = (self.cursor as f32 - delay).rem_euclid(self.samples.len() as f32);
        let index = position.floor() as usize % self.samples.len();
        let next = (index + 1) % self.samples.len();

        self.samples[index] + (self.samples[next] - self.samples[index]) * position.fract()
    }

    pub(crate) fn diffuse(&mut self, input: f32) -> f32 {
        let delayed = self.next();

        // All-pass diffusion spreads an impulse without changing its spectral balance.
        self.push(input + delayed * 0.57);

        delayed - input * 0.57
    }
}
