#[macro_use]
extern crate log;
extern crate env_logger as logger;

// Standard Library
use std::env;

// Ecternal Library
// use serde_json::{json, Result};
// use serde_json::{Result};
use chrono::{DateTime, Duration, Local};
use clap::Parser;
use serde::{Deserialize, Serialize};
use serde_json::json;

// Synerex Library
use synerex_api::api;

use json_ld_utils::{
    load_json_ld, scan_json_ld_obj, AT_CONTEXT, AT_ID, AT_TYPE, DBP_BASE_URL, DBP_BREWER_INFO,
    DBP_BREWER_INPUT, DBP_BREWER_OUTPUT_STORE, DBP_BREWING_ARGUMENT, DBP_DATASET, DBP_KEY,
    DBP_PATTERN, DBP_RWD_BREWING_DEMAND, DBP_RWD_BREWING_SUPPLY, DBP_TIME_PERIOD_END,
    DBP_TIME_PERIOD_START, SC_DISTRIBUTION, SC_NAME, SC_VALUE,
};

mod protocols;
mod utils;

mod data_brewer_micro;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    #[arg(
        short = 'j',
        long = "json_ld",
        value_name = "RealWorldDataset JSON-LD List API URL",
        default_value = "https://dev-rwdb.srv.exdata.co.jp/api/v0/dataset/1/?format=json"
    )]
    json_ld: String,
    #[arg(
        short = 'l',
        long = "log_level",
        value_name = "Log Level (ERROR, INFO, DEBUG)",
        default_value = "INFO"
    )]
    log_level: String,
}

async fn process_demand(json_ld: &str) {
    let loaded_json_ld = load_json_ld(json_ld, 6, false).await.unwrap();
    info!(
        "{} Scanned Message: {:?}",
        DBP_RWD_BREWING_DEMAND, loaded_json_ld
    );

    match loaded_json_ld[DBP_BREWER_INFO][SC_NAME].as_str().unwrap() {
        "roundOff" => {
            println!("This is demand for round_to_decimal_places program");
            // TODO: Implement multiple data_set processing
            let data_set = match loaded_json_ld[DBP_BREWER_INPUT][0]["schema:dataset"]
                [SC_DISTRIBUTION][0]
                .as_object()
            {
                Some(data_set) => data_set,
                None => {
                    eprintln!("Error: DATASET is missing");
                    return;
                }
            };
            info!("data_set: {:?}", data_set);

            let data_set_pattern = match data_set[DBP_PATTERN].as_str() {
                Some(pattern) => pattern,
                None => {
                    eprintln!("Error: DBP_PATTERN is missing");
                    return;
                }
            };
            println!("data_set_pattern: {:?}", data_set_pattern);
            match data_set_pattern {
                "%Y/%Y-%m-%d.csv" => {
                    println!("data_set_pattern: %Y/%Y-%m-%d.csv");
                }
                _ => {
                    eprintln!("Error: Unknown data_set_pattern");
                }
            }
        }
        _ => {
            println!("This is NOT demand for this program");
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // get request
    let args = Args::parse();
    env::set_var("RUST_LOG", args.log_level);
    logger::init();

    let start_time = Local::now();
    info!("Started Program at {}", start_time.format("%F %T %:z"));

    println!("Received json_ld: {}", args.json_ld);
    process_demand(args.json_ld.as_str()).await;
    let finish_time = Local::now();
    info!("Finished Program at {}", finish_time.format("%F %T %:z"));
    Ok(())
}
