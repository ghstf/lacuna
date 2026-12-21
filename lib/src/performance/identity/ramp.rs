use rand::{RngExt, rngs::SmallRng};

use crate::{config::FamilyRange, performance::sound::SoundTargets};

use crate::config::identity::PadFamily;
use crate::config::identity::PercussionFamily;
use crate::config::identity::StringsFamily;
use crate::config::identity::{BellFamily, NoiseFamily};

// Store unclipped offsets so changing emotions never erodes a family trim.
pub(super) struct Ramp<const N: usize> {
    from: [f32; N],
    current: [f32; N],
    target: [f32; N],
    elapsed: f32,
    duration: f32,
}

impl<const N: usize> Ramp<N> {
    pub(super) fn new(duration: f32) -> Self {
        Self {
            from: [0.0; N],
            current: [0.0; N],
            target: [0.0; N],
            elapsed: duration,
            duration,
        }
    }

    fn retarget(&mut self, baseline: [f32; N], ranges: [FamilyRange; N], random: &mut SmallRng) {
        self.from = self.current;
        self.target = std::array::from_fn(|index| {
            let range = ranges[index];
            (range.center + random.random_range(-1.0..1.0) * range.radius).clamp(0.0, 1.0)
                - baseline[index]
        });
        self.elapsed = 0.0;
    }

    pub(super) fn advance(&mut self, bars: f32) {
        self.elapsed = (self.elapsed + bars).min(self.duration);
        let t = self.elapsed / self.duration;
        // Smoothstep gives each transformation zero velocity at its endpoints.
        let amount = t * t * (3.0 - 2.0 * t);
        self.current = std::array::from_fn(|index| {
            self.from[index] + (self.target[index] - self.from[index]) * amount
        });
    }

    pub(super) fn active(&self) -> bool {
        self.elapsed < self.duration
    }
}

impl Ramp<3> {
    pub(super) fn target_percussion(
        &mut self,
        baseline: &SoundTargets,
        family: PercussionFamily,
        random: &mut SmallRng,
    ) {
        self.retarget(
            [
                baseline.percussion.tone,
                baseline.percussion.decay,
                baseline.percussion.corrosion,
            ],
            [family.tone, family.decay, family.corrosion],
            random,
        );
    }

    pub(super) fn apply_percussion(&self, targets: &mut SoundTargets) {
        targets.percussion.tone = (targets.percussion.tone + self.current[0]).clamp(0.0, 1.0);
        targets.percussion.decay = (targets.percussion.decay + self.current[1]).clamp(0.0, 1.0);
        targets.percussion.corrosion =
            (targets.percussion.corrosion + self.current[2]).clamp(0.0, 1.0);
    }
}

impl Ramp<11> {
    pub(super) fn target_pad(
        &mut self,
        baseline: &SoundTargets,
        family: PadFamily,
        random: &mut SmallRng,
    ) {
        self.retarget(
            [
                baseline.pad.timbre.bloom,
                baseline.pad.timbre.fade,
                baseline.pad.timbre.color,
                baseline.pad.timbre.glass,
                baseline.pad.timbre.shadow,
                baseline.pad.timbre.shimmer,
                baseline.pad.timbre.unison,
                baseline.pad.timbre.detune,
                baseline.pad.timbre.motion,
                baseline.pad.timbre.swarm,
                baseline.pad_reverb.mix,
            ],
            [
                family.bloom,
                family.fade,
                family.color,
                family.glass,
                family.shadow,
                family.shimmer,
                family.unison,
                family.detune,
                family.motion,
                family.swarm,
                family.reverb_mix,
            ],
            random,
        );
    }

    pub(super) fn apply_pad(&self, targets: &mut SoundTargets) {
        targets.pad.timbre.bloom = (targets.pad.timbre.bloom + self.current[0]).clamp(0.0, 1.0);
        targets.pad.timbre.fade = (targets.pad.timbre.fade + self.current[1]).clamp(0.0, 1.0);
        targets.pad.timbre.color = (targets.pad.timbre.color + self.current[2]).clamp(0.0, 1.0);
        targets.pad.timbre.glass = (targets.pad.timbre.glass + self.current[3]).clamp(0.0, 1.0);
        targets.pad.timbre.shadow = (targets.pad.timbre.shadow + self.current[4]).clamp(0.0, 1.0);
        targets.pad.timbre.shimmer = (targets.pad.timbre.shimmer + self.current[5]).clamp(0.0, 1.0);
        targets.pad.timbre.unison = (targets.pad.timbre.unison + self.current[6]).clamp(0.0, 1.0);
        targets.pad.timbre.detune = (targets.pad.timbre.detune + self.current[7]).clamp(0.0, 1.0);
        targets.pad.timbre.motion = (targets.pad.timbre.motion + self.current[8]).clamp(0.0, 1.0);
        targets.pad.timbre.swarm = (targets.pad.timbre.swarm + self.current[9]).clamp(0.0, 1.0);
        targets.pad_reverb.mix = (targets.pad_reverb.mix + self.current[10]).clamp(0.0, 1.0);
    }
}

impl Ramp<10> {
    pub(super) fn target_strings(
        &mut self,
        baseline: &SoundTargets,
        family: StringsFamily,
        random: &mut SmallRng,
    ) {
        self.retarget(
            [
                baseline.strings.parameters.timbre.material,
                baseline.strings.parameters.timbre.tension,
                baseline.strings.parameters.timbre.attack,
                baseline.strings.parameters.timbre.decay,
                baseline.strings.parameters.timbre.body,
                baseline.strings.parameters.timbre.detune,
                baseline.strings.parameters.strum,
                baseline.strings.distortion.timbre.drive,
                baseline.strings.distortion.timbre.feedback,
                baseline.strings.reverb.mix,
            ],
            [
                family.material,
                family.tension,
                family.attack,
                family.decay,
                family.body,
                family.detune,
                family.strum,
                family.drive,
                family.feedback,
                family.reverb_mix,
            ],
            random,
        );
    }

    pub(super) fn apply_strings(&self, targets: &mut SoundTargets) {
        targets.strings.parameters.timbre.material =
            (targets.strings.parameters.timbre.material + self.current[0]).clamp(0.0, 1.0);
        targets.strings.parameters.timbre.tension =
            (targets.strings.parameters.timbre.tension + self.current[1]).clamp(0.0, 1.0);
        targets.strings.parameters.timbre.attack =
            (targets.strings.parameters.timbre.attack + self.current[2]).clamp(0.0, 1.0);
        targets.strings.parameters.timbre.decay =
            (targets.strings.parameters.timbre.decay + self.current[3]).clamp(0.0, 1.0);
        targets.strings.parameters.timbre.body =
            (targets.strings.parameters.timbre.body + self.current[4]).clamp(0.0, 1.0);
        targets.strings.parameters.timbre.detune =
            (targets.strings.parameters.timbre.detune + self.current[5]).clamp(0.0, 1.0);
        targets.strings.parameters.strum =
            (targets.strings.parameters.strum + self.current[6]).clamp(0.0, 1.0);
        targets.strings.distortion.timbre.drive =
            (targets.strings.distortion.timbre.drive + self.current[7]).clamp(0.0, 1.0);
        targets.strings.distortion.timbre.feedback =
            (targets.strings.distortion.timbre.feedback + self.current[8]).clamp(0.0, 1.0);
        targets.strings.reverb.mix = (targets.strings.reverb.mix + self.current[9]).clamp(0.0, 1.0);
    }
}

impl Ramp<8> {
    pub(super) fn target_noise(
        &mut self,
        baseline: &SoundTargets,
        family: NoiseFamily,
        random: &mut SmallRng,
    ) {
        self.retarget(
            [
                baseline.noise.parameters.timbre.mix_a,
                baseline.noise.parameters.timbre.mix_b,
                baseline.noise.parameters.timbre.mix_c,
                baseline.noise.parameters.timbre.composite,
                baseline.noise.parameters.timbre.texture,
                baseline.noise.parameters.timbre.drive,
                baseline.noise.parameters.timbre.high_tone,
                baseline.noise.reverb.mix,
            ],
            [
                family.mix_a,
                family.mix_b,
                family.mix_c,
                family.composite,
                family.texture,
                family.drive,
                family.high_tone,
                family.reverb_mix,
            ],
            random,
        );
    }

    pub(super) fn apply_noise(&self, targets: &mut SoundTargets) {
        targets.noise.parameters.timbre.mix_a =
            (targets.noise.parameters.timbre.mix_a + self.current[0]).clamp(0.0, 1.0);
        targets.noise.parameters.timbre.mix_b =
            (targets.noise.parameters.timbre.mix_b + self.current[1]).clamp(0.0, 1.0);
        targets.noise.parameters.timbre.mix_c =
            (targets.noise.parameters.timbre.mix_c + self.current[2]).clamp(0.0, 1.0);
        targets.noise.parameters.timbre.composite =
            (targets.noise.parameters.timbre.composite + self.current[3]).clamp(0.0, 1.0);
        targets.noise.parameters.timbre.texture =
            (targets.noise.parameters.timbre.texture + self.current[4]).clamp(0.0, 1.0);
        targets.noise.parameters.timbre.drive =
            (targets.noise.parameters.timbre.drive + self.current[5]).clamp(0.0, 1.0);
        targets.noise.parameters.timbre.high_tone =
            (targets.noise.parameters.timbre.high_tone + self.current[6]).clamp(0.0, 1.0);
        targets.noise.reverb.mix = (targets.noise.reverb.mix + self.current[7]).clamp(0.0, 1.0);
    }
}

impl Ramp<4> {
    pub(super) fn target_bell(
        &mut self,
        baseline: &SoundTargets,
        family: BellFamily,
        random: &mut SmallRng,
    ) {
        let timbre = baseline.bell.parameters.timbre;
        self.retarget(
            [
                timbre.brightness,
                timbre.hum,
                timbre.decay,
                baseline.bell.reverb.mix,
            ],
            [
                family.brightness,
                family.hum,
                family.decay,
                family.reverb_mix,
            ],
            random,
        );
    }

    pub(super) fn apply_bell(&self, targets: &mut SoundTargets) {
        let [brightness, hum, decay, reverb_mix] = self.current;
        let timbre = &mut targets.bell.parameters.timbre;
        timbre.brightness = (timbre.brightness + brightness).clamp(0.0, 1.0);
        timbre.hum = (timbre.hum + hum).clamp(0.0, 1.0);
        timbre.decay = (timbre.decay + decay).clamp(0.0, 1.0);
        targets.bell.reverb.mix = (targets.bell.reverb.mix + reverb_mix).clamp(0.0, 1.0);
    }
}
