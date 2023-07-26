#[macro_use]
extern crate log;
extern crate env_logger as logger;

// use serde_json::{json, Result};

// use serde_json::{Result};
use std::fs::File;
use std::io::Read;
use serde::{Deserialize, Serialize};
use clap::Parser;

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

// async fn fetch_json_data(url: &str) -> Result<Value, Box<dyn Error>>{
//     // コマンドライン引数で指定したURLからJsonファイルを読み込む
//     let client = Client::new();
//     let response = client.get(url).send().await?;
//     if !response.status().is_success(){
//         return Err("Request failed with a non-success status".into());
//     }
//     let json_data : Value = response.j;
//     Ok(json_data)
// }

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // get request
    
    let args = Args::parse();
    let url = args.json_ld;

    let contents = reqwest::get(url.as_str()).await?.text().await?;

    println!("{:?}", contents);
    Ok(())

    
}