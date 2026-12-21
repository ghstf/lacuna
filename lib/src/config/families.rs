use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FamilyRange {
    pub(crate) center: f32,
    pub(crate) radius: f32,
}

impl FamilyRange {
    fn validate(self, path: &str) -> Result<(), String> {
        for (name, value) in [("center", self.center), ("radius", self.radius)] {
            if !(0.0..=1.0).contains(&value) {
                return Err(format!(
                    "{path}.{name}: expected a finite value between 0 and 1"
                ));
            }
        }

        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BassFamilyShape {
    pub(crate) morph: FamilyRange,
    pub(crate) warp: FamilyRange,
    pub(crate) sub: FamilyRange,
    pub(crate) filter: FamilyRange,
    pub(crate) resonance: FamilyRange,
    pub(crate) glide: FamilyRange,
    pub(crate) release: FamilyRange,
    pub(crate) drive: FamilyRange,
}

impl BassFamilyShape {
    fn validate(self, path: &str) -> Result<(), String> {
        for (name, range) in [
            ("morph", self.morph),
            ("warp", self.warp),
            ("sub", self.sub),
            ("filter", self.filter),
            ("resonance", self.resonance),
            ("glide", self.glide),
            ("release", self.release),
            ("drive", self.drive),
        ] {
            range.validate(&format!("{path}.{name}"))?;
        }

        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BassFamilies {
    pub(crate) round: BassFamilyShape,
    pub(crate) rubber: BassFamilyShape,
    pub(crate) reed: BassFamilyShape,
    pub(crate) buzz: BassFamilyShape,
}

impl BassFamilies {
    pub(super) fn validate(self) -> Result<(), String> {
        for (name, shape) in [
            ("round", self.round),
            ("rubber", self.rubber),
            ("reed", self.reed),
            ("buzz", self.buzz),
        ] {
            shape.validate(&format!("bass.families.{name}"))?;
        }

        Ok(())
    }
}
