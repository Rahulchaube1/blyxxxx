// This implementation also goes into executables produced by the native backend.
pub(crate) fn scaled_cosine(left: &[f64], right: &[f64]) -> Result<f64, &'static str> {
    if left.len() != right.len() {
        return Err("cosine_similarity requires vectors of equal length");
    }
    let mut left_scale = 0.0_f64;
    let mut right_scale = 0.0_f64;
    for (&x, &y) in left.iter().zip(right) {
        if !x.is_finite() || !y.is_finite() {
            return Err("cosine_similarity requires finite coordinates");
        }
        left_scale = left_scale.max(x.abs());
        right_scale = right_scale.max(y.abs());
    }
    if left_scale == 0.0 || right_scale == 0.0 {
        return Err("cosine_similarity is undefined for an empty or zero vector");
    }

    // Divide directly. A reciprocal of a subnormal scale can overflow.
    let (mut dot, mut correction, mut left_norm, mut right_norm) = (0.0_f64, 0.0, 0.0, 0.0);
    for (&x, &y) in left.iter().zip(right) {
        let x = x / left_scale;
        let y = y / right_scale;
        let product = x * y;
        let next = dot + product;
        correction += if dot.abs() >= product.abs() {
            (dot - next) + product
        } else {
            (product - next) + dot
        };
        dot = next;
        left_norm += x * x;
        right_norm += y * y;
    }
    Ok(((dot + correction) / (left_norm * right_norm).sqrt()).clamp(-1.0, 1.0))
}
