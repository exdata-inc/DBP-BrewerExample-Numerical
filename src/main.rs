use std::io;

fn round_to_decimal_places(value: f64, decimal_places: u32) -> f64{
    let multiplier = 10_f64.powi(decimal_places as i32);
    (value * multiplier).round() / multiplier
}

fn main() {
    println!("Enter a number:");
    let mut input = String::new();

    match io::stdin().read_line(&mut input) {
        Ok(_) => {
            match input.trim().parse::<f64>() {
                Ok(number) => {
                    let rounded_number = round_to_decimal_places(number, 2);
                    println!("Rounded number: {}", rounded_number);
                }
                Err(_) => println!("Invalid number entered."),
            }
        }
        Err(_) => println!("Failed to read input."),
    }
}