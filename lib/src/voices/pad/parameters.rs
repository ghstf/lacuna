use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PadTimbre {
    pub bloom: f32,
    pub fade: f32,
    pub color: f32,
    pub glass: f32,
    pub shadow: f32,
    pub drift: f32,
    pub motion: f32,
    pub unison: f32,
    pub detune: f32,
    pub width: f32,
    pub breath: f32,
    pub swarm: f32,
    pub clash: f32,
    pub shimmer: f32,
    pub space: f32,
    pub depth: f32,
    pub erosion: f32,
}

impl PadTimbre {
    pub(crate) fn continuous(self) -> [(&'static str, f32); 17] {
        [
            ("bloom", self.bloom),
            ("fade", self.fade),
            ("color", self.color),
            ("glass", self.glass),
            ("shadow", self.shadow),
            ("drift", self.drift),
            ("motion", self.motion),
            ("unison", self.unison),
            ("detune", self.detune),
            ("width", self.width),
            ("breath", self.breath),
            ("swarm", self.swarm),
            ("clash", self.clash),
            ("shimmer", self.shimmer),
            ("space", self.space),
            ("depth", self.depth),
            ("erosion", self.erosion),
        ]
    }

    pub(crate) fn interpolate(self, target: Self, amount: f32) -> Self {
        let lerp = |a: f32, b: f32| a + (b - a) * amount;

        Self {
            bloom: lerp(self.bloom, target.bloom),
            fade: lerp(self.fade, target.fade),
            color: lerp(self.color, target.color),
            glass: lerp(self.glass, target.glass),
            shadow: lerp(self.shadow, target.shadow),
            drift: lerp(self.drift, target.drift),
            motion: lerp(self.motion, target.motion),
            unison: lerp(self.unison, target.unison),
            detune: lerp(self.detune, target.detune),
            width: lerp(self.width, target.width),
            breath: lerp(self.breath, target.breath),
            swarm: lerp(self.swarm, target.swarm),
            clash: lerp(self.clash, target.clash),
            shimmer: lerp(self.shimmer, target.shimmer),
            space: lerp(self.space, target.space),
            depth: lerp(self.depth, target.depth),
            erosion: lerp(self.erosion, target.erosion),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PadParameters {
    pub timbre: PadTimbre,
    pub low_cut: f32,
    pub level: f32,
}

impl PadParameters {
    pub(crate) fn interpolate(self, target: Self, amount: f32) -> Self {
        Self {
            timbre: self.timbre.interpolate(target.timbre, amount),
            low_cut: self.low_cut + (target.low_cut - self.low_cut) * amount,
            level: self.level + (target.level - self.level) * amount,
        }
    }
}
