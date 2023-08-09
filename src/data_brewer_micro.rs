pub fn round_to_decimal_places(value: f64, decimal_place: usize) -> f64{
    let multiplier = 10_f64.powi(decimal_place as i32);
    (value * multiplier).round() / multiplier
}

