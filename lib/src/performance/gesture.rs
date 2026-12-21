use glam::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    Morph,
    Rebirth,
}

/// Recognize straight strokes in either direction, using logical pixel coordinates.
pub fn recognize(points: &[Vec2]) -> Option<Gesture> {
    let first = *points.first()?;
    let last = *points.last()?;
    if points.len() < 2 || points.iter().any(|point| !point.is_finite()) {
        return None;
    }

    let (min, max) = points.iter().fold((first, first), |(min, max), point| {
        (min.min(*point), max.max(*point))
    });
    let span = max - min;
    let displacement = (last - first).abs();
    let length: f32 = points
        .windows(2)
        .map(|pair| pair[0].distance(pair[1]))
        .sum();

    // Reject short or curved strokes, then require a clearly dominant axis.
    if span.max_element() < 28.0 || displacement.length() < length * 0.72 {
        return None;
    }

    if span.x >= span.y * 1.6 && displacement.x >= span.x * 0.7 {
        Some(Gesture::Morph)
    } else if span.y >= span.x * 1.6 && displacement.y >= span.y * 0.7 {
        Some(Gesture::Rebirth)
    } else {
        None
    }
}
