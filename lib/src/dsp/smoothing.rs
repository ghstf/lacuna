/// Fraction of the remaining distance covered during one update for an exponential time constant.
pub(crate) fn coefficient(seconds: f32, time_constant: f32) -> f32 {
    1.0 - (-seconds / time_constant).exp()
}

/// Per-sample coefficient, preserving the time constant across sample rates.
pub(crate) fn sample_coefficient(rate: f32, time_constant: f32) -> f32 {
    1.0 - (-1.0 / (rate * time_constant)).exp()
}

pub(crate) fn approach(current: &mut f32, target: f32, coefficient: f32) {
    *current += (target - *current) * coefficient;
}
