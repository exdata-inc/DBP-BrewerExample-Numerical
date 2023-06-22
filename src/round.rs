fn round_to_decimal_places(value: f64, decimal_places: u32) -> f64{
    let multiplier = 10_f64.powi(decimal_places as i32);
    (value * multiplier).round() / multiplier
}

fn main(){
    let value = 3.14159;
    let rounded_value = round_to_decimal_places(value, 2);
    println("Rounded value: {}", rounded_value);
}