use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StringTimbre {
    pub material: f32,
    pub tension: f32,
    pub decay: f32,
    pub attack: f32,
    pub body: f32,
    pub detune: f32,
}

impl StringTimbre {
    pub(crate) fn continuous(self) -> [(&'static str, f32); 6] {
        [
            ("material", self.material),
            ("tension", self.tension),
            ("decay", self.decay),
            ("attack", self.attack),
            ("body", self.body),
            ("detune", self.detune),
        ]
    }

    pub(crate) fn interpolate(self, target: Self, amount: f32) -> Self {
        let lerp = |from: f32, to: f32| from + (to - from) * amount;

        Self {
            material: lerp(self.material, target.material),
            tension: lerp(self.tension, target.tension),
            decay: lerp(self.decay, target.decay),
            attack: lerp(self.attack, target.attack),
            body: lerp(self.body, target.body),
            detune: lerp(self.detune, target.detune),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StringParameters {
    pub timbre: StringTimbre,
    pub level: f32,
    pub strum: f32,
}
