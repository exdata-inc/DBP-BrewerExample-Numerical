#[macro_use]
extern crate log;
extern crate env_logger as logger;

// use serde_json::{json, Result};

// use serde_json::{Result};
use std::fs::File;
use std::io::Read;
use prost_types::SourceContext;
use std::error::Error;

use serde::{Deserialize, Serialize};
use clap::Parser;
use serde_json::Value;

mod json_ld_loader;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    #[arg(short = 'j', long = "json_ld", value_name = "RealWorldDataset JSON-LD List API URL", default_value = "https://dev-rwdb.srv.exdata.co.jp/api/v0/dataset/1/?format=json")]
    json_ld: String,
}


fn round_to_decimal_places(value: f64, decimal_places: u32) -> f64 {
    let multiplier = 10_f64.powi(decimal_places as i32);
    (value * multiplier).round() / multiplier
}

#[derive(Debug, Serialize, Deserialize)]
struct Data {
    time: String,
    longitude: String,
    latitude: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct Dataset {
    data: Vec<Data>,
}



async fn fetch_json_data(url:String) -> Result<Value, Box<dyn Error>>{
    let contents = reqwest::get(url.as_str()).await?;

    if !contents.status().is_success(){
        return Err("Request failed with a non-success status".into());
    }

    let json_text = contents.text().await?;
    let json_data  :Value = serde_json::from_str(&json_text)?;

    Ok(json_data)
    
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // get request
    
    let args = Args::parse();
    let url = args.json_ld;

    match fetch_json_data(url).await {
        Ok(json_data) => {
            if let Some(obj) = json_data.as_object() {
                for key in obj.keys(){
                    println!("Key: {}", key);
                }
                for value in obj.values(){
                    println!("Value: {}", value);
                }
            }
        }
        Err(err) => eprintln!("Error : {}", err),
    }

    Ok(())

    
}