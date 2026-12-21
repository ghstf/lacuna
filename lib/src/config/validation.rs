/// Validate normalized controls while retaining the full configuration path.
pub(super) fn normalized(path: &str, values: &[(&str, f32)]) -> Result<(), String> {
    for (name, value) in values {
        if !(0.0..=1.0).contains(value) {
            return Err(format!(
                "{path}.{name}: expected a finite value between 0 and 1"
            ));
        }
    }

    Ok(())
}
