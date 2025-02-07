#[macro_use]
extern crate log;
extern crate env_logger as logger;

// Standard Library
use std::env;
use regex::Regex;

// Ecternal Library
// use serde_json::{json, Result};
// use serde_json::{Result};
use chrono::{DateTime, Duration, Local};
use clap::Parser;
use serde_json::{Map, Value}; 

use json_ld_utils::{
    load_json_ld, scan_json_ld_obj, AT_CONTEXT, AT_ID, AT_TYPE, DBP_BASE_URL, DBP_BREWER_INFO,
    DBP_BREWER_INPUT, DBP_BREWER_OUTPUT_STORE, DBP_BREWING_ARGUMENT, DBP_DATASET, DBP_KEY,
    DBP_PATTERN, DBP_RWD_BREWING_DEMAND, DBP_RWD_BREWING_SUPPLY, DBP_TIME_PERIOD_END,
    DBP_TIME_PERIOD_START, SC_DISTRIBUTION, SC_NAME, SC_VALUE, SC_DATASET
};
use utils::extract_data_sets;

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

// TODO: Implement the function to extract ANY brewing arguments
fn get_brewing_arguments(v: &Map<String, Value> )-> Result<Vec<Map<String, Value>>, Box<dyn std::error::Error>> {
    let mut brewing_arguments_array: Vec<Map<String, Value>> = Vec::new(); 
    if let Some(brewing_argument) = v[DBP_BREWING_ARGUMENT].as_array() {
        for arg in brewing_argument {
            if let Some(key) = arg[DBP_KEY].as_str() {
                if key == "target_column_key" {
                    println!("target_column_key is detected");
                    if let Some(value) = arg[SC_VALUE].as_str() {
                        let mut map: Map<String, Value> = Map::new();
                        map.insert(key.to_string(), Value::String(value.to_string())); 
                        brewing_arguments_array.push(map);
                    }
                }
                if key == "decimal_place" {
                    println!("decimal_place is detected");
                    if let Some(value) = arg[SC_VALUE].as_i64() {
                        match TryInto::<usize>::try_into(value) {
                            Ok(value_usize) => {
                                println!("value_usize: {}", value_usize);
                                let mut map: Map<String, Value> = Map::new();
                                map.insert(key.to_string(), Value::Number(value_usize.into())); 
                                brewing_arguments_array.push(map);

                            }
                            Err(_) => {
                                eprintln!("Cannot convert negative i64 to usize");
                                return Err("Error: decimal_place is missing".into());
                            }
                        }
                    }
                }
            }
        }
        return Ok(brewing_arguments_array);
    }
    else{
        eprintln!("Error: DBP_BREWING_ARGUMENT is missing");
        return Err("Error: DBP_BREWING_ARGUMENT is missing".into());
    }
}

fn extract_minimum_unit(output_pattern: &str) -> Option<Duration> {
    let re = Regex::new(r"%([YmdHMS])").unwrap_or_else(|e| {
        eprintln!("Failed to compile regex: {}", e);
        std::process::exit(1);
    });
    let captures: Vec<_> = re.captures_iter(output_pattern).collect();

    let mut min_duration: Option<Duration> = None;

    for capture in captures {
        let duration = match &capture[1] {
            "Y" => Some(Duration::days(365)),
            "m" => Some(Duration::days(30)),
            "d" => Some(Duration::days(1)),
            "H" => Some(Duration::hours(1)),
            "M" => Some(Duration::minutes(1)),
            "S" => Some(Duration::seconds(1)),
            _ => None,
        };
        
        if let Some(d) = duration {
            min_duration = match min_duration {
                Some(existing) => Some(if d < existing { d } else { existing }),
                None => Some(d),
            };
        }
    }

    min_duration
}

async fn process_demand(json_ld: &str) -> Result<(), Box<dyn std::error::Error>> {
    let loaded_json_ld: serde_json::Map<String, serde_json::Value> = load_json_ld(json_ld, 6, false).await
        .unwrap_or_else(|e| {
            eprintln!("Failed to load JSON-LD: {}", e);
            std::process::exit(1);
        });
    info!(
        "{} Scanned Message: {:?}",
        DBP_RWD_BREWING_DEMAND, loaded_json_ld
    );

    let brewing_schema_name = loaded_json_ld[DBP_BREWER_INFO][SC_NAME].as_str().unwrap_or_else(||{
        eprintln!("Failed to extract brewing schema name");
        std::process::exit(1);
    });

    match brewing_schema_name {
        "roundOff" => {
            println!("This is demand for round_to_decimal_places program");

            // Extract brewing arguments
            let brewing_arguments= match get_brewing_arguments(&loaded_json_ld){
                Ok(brewing_arguments) => brewing_arguments,
                Err(e) => {
                    eprintln!("Failed to extract brewing_arguments: {}", e);
                    return Err(e);
                }
            };
            info!("brewing_arguments: {:?}", brewing_arguments);

            // Extract output information
            let output_path = loaded_json_ld[DBP_BREWER_OUTPUT_STORE][DBP_BASE_URL]
                .as_str()
                .ok_or("Error: DBP_BASE_URL is missing")?;
            let data_output_path_pattern = loaded_json_ld[DBP_BREWER_OUTPUT_STORE][DBP_PATTERN]
                .as_str()
                .ok_or("Error: DBP_PATTERN is missing")?;
            let dt_start: DateTime<Local> = Into::into(
                DateTime::parse_from_rfc3339(
                    loaded_json_ld[DBP_TIME_PERIOD_START]
                    .as_str()
                    .ok_or("Error: DBP_TIME_PERIOD_START is missing")?
                ).map_err(|_| "Error: Invalid date format for DBP_TIME_PERIOD_START")?
            );
            let dt_end: DateTime<Local> = Into::into(
                DateTime::parse_from_rfc3339(
                    loaded_json_ld[DBP_TIME_PERIOD_END]
                    .as_str()
                    .ok_or("Error: DBP_TIME_PERIOD_END is missing")?
                ).map_err(|_| "Error: Invalid date format for DBP_TIME_PERIOD_END")?
            );
            let duration = extract_minimum_unit(data_output_path_pattern)
                .ok_or("Error: Invalid output pattern")?;

            info!("output_path: {}", output_path);
            info!("data_output_path_pattern: {}", data_output_path_pattern);
            info!("dt_start: {}", dt_start);
            info!("dt_end: {}", dt_end);
            info!("duration: {:?}", duration);


            // Extract data_sets
            let data_sets = match extract_data_sets(&loaded_json_ld) {
                Ok(datasets) => datasets,
                Err(e) => {
                    eprintln!("Failed to extract datasets: {}", e);
                    return Err(e);
                }
            };
            info!("data_sets: {:?}", data_sets);

            let mut data_set_patterns: Vec<String> = Vec::new();
            
            for data_set in data_sets {
                info!("data_set: {:?}", data_set);
                if let Some(data_set_array) = data_set.as_array() {
                    info!("data_set_object: {:?}", data_set_array);
                    for data_set_object in data_set_array {
                        if let Some(pattern_value) =
                            data_set_object.get(DBP_PATTERN).and_then(|v| v.as_str())
                        {
                            data_set_patterns.push(pattern_value.to_string());
                        } else {
                            eprintln!("Error: DBP_PATTERN is missing");
                            return Err("Error: DBP_PATTERN is missing".into());
                        }
                    }
                }
                println!("data_set_patterns: {:?}", data_set_patterns);
                for data_set_pattern in data_set_patterns.clone() {
                    match data_set_pattern.as_str() {
                        "%Y/%Y-%m-%d.csv" => {
                            println!("data_set_pattern: %Y/%Y-%m-%d.csv");
                        }
                        _ => {
                            eprintln!("Error: Unknown data_set_pattern");
                            return Err("Error: Unknown data_set_pattern".into());
                        }
                    }
                }
            }

            Ok(())
        }
        _ => {
            println!("This is NOT demand for this program");
            return Err("This is NOT demand for this program".into());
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
    process_demand(args.json_ld.as_str()).await?;
    let finish_time = Local::now();
    info!("Finished Program at {}", finish_time.format("%F %T %:z"));
    Ok(())
}
