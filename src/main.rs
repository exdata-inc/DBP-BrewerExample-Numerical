#[macro_use]
extern crate log;
extern crate env_logger as logger;

// Standard Library
use std::env;
use regex::Regex;

// Ecternal Library
use chrono::{DateTime, Duration, Local};
use clap::Parser;
use serde_json::{Map, Value}; 

use json_ld_utils::{
    load_json_ld, scan_json_ld_obj, DBP_BASE_URL, DBP_BREWER_INFO, DBP_BREWER_OUTPUT_STORE, DBP_BREWING_ARGUMENT, DBP_KEY,
    DBP_PATTERN, DBP_RWD_BREWING_DEMAND, DBP_TIME_PERIOD_END,
    DBP_TIME_PERIOD_START, SC_NAME, SC_VALUE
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
                    if let Some(value) = arg[SC_VALUE].as_str() {
                        let mut map: Map<String, Value> = Map::new();
                        map.insert(key.to_string(), Value::String(value.to_string())); 
                        brewing_arguments_array.push(map);
                    }
                }
                if key == "decimal_place" {
                    if let Some(value) = arg[SC_VALUE].as_i64() {
                        match TryInto::<usize>::try_into(value) {
                            Ok(value_usize) => {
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

fn store_brewed_csv_data(brewed_data: Vec<Vec<String>>, header_record: &csv::StringRecord, output_path: &str, year_str: &str, date_str: &str) -> Result<(), Box<dyn std::error::Error>> {
    match output_path {
        _ if output_path.starts_with(protocols::FILE) => { 
            let brewed_info_output_path = output_path.to_string().replace(protocols::FILE, "");
            let data_set_output_path = format!("{}{}/{}.csv", brewed_info_output_path, year_str, date_str);
            info!("data_set_output_path: {}", data_set_output_path);
            let brewed_csv_data = utils::create_csv_data(brewed_data, header_record);
            info!("brewed_csv_data: {:?}", brewed_csv_data);
            std::fs::write(data_set_output_path, brewed_csv_data)?;
            Ok(())
        }
        // _ if  data_set_base_path.starts_with(protocols::FTP) => {},   // TODO: Implement this!
        // _ if  data_set_base_path.starts_with(protocols::HTTP) => {},  // TODO: Implement this!
        // _ if  data_set_base_path.starts_with(protocols::HTTPS) => {}, // TODO: Implement this!
        _ => {
            eprintln!("Error: Unknown output_path pattern");
            return Err("Error: Unknown output_path pattern".into());
        }
    }
}

fn brewing_csv_data(
    pattern: &str,
    data_set_base_path: &str,
    brewing_arguments: &Vec<Map<String, Value>>,
    output_path: &str,
    dt_start: &DateTime<Local>,
    dt_end: &DateTime<Local>,
    duration: &Duration,
) -> Result<(), Box<dyn std::error::Error>> {
    match pattern {
        "%Y/%Y-%m-%d.csv" => {
            match data_set_base_path {
                _ if data_set_base_path.starts_with(protocols::FILE) => { 
                    let file_path = data_set_base_path.to_string().replace(protocols::FILE, "");
                    let mut dt = *dt_start;
                    while dt <= *dt_end {
                            let year_str = dt.format("%Y").to_string();
                            let date_str = dt.format("%Y-%m-%d").to_string();
                            let data_set_path = format!("{}{}/{}.csv",file_path, year_str, date_str);
                            info!("data_set_path: {}", data_set_path);
                            let file = std::fs::File::open(&data_set_path).map_err(|e| {
                                eprintln!("Error opening file {}: {}", data_set_path, e);
                                Box::<dyn std::error::Error>::from("Error: Unable to open file")
                            })?;
                            let mut csv_reader = csv::ReaderBuilder::new().from_reader(file);
                            let header_record = csv_reader.headers()?.clone();
                            info!("header_record: {:?}", header_record);
                            let mut brewed_data: Vec<Vec<String>> = Vec::new(); 
                            for arg in brewing_arguments {
                                if let Some(value) = arg.get("target_column_key") {
                                    let target_key = value.as_str().unwrap_or("");
                                    if header_record.iter().any(|h| h == target_key) {
                                        info!("Found matching target_column_key in header: {}", target_key);
                                        for record in csv_reader.records() {
                                            let record = record?;
                                            let mut brewed_new_record: Vec<String> = record.iter().map(|s| s.to_string()).collect();
                                            if let Some(record_value) = record.get(header_record.iter().position(|h| h == target_key).unwrap()) {
                                                info!("Corresponding record value: {}", record_value);
                                                let decimal_place = value.as_u64().unwrap_or(0);
                                                let brewed_value = data_brewer_micro::round_to_decimal_places(record_value.parse::<f64>()?, decimal_place as usize); 
                                                info!("brewed_value: {}", brewed_value);
                                                brewed_new_record[header_record.iter().position(|h| h == target_key).unwrap()] = brewed_value.to_string();
                                                brewed_data.push(brewed_new_record); 
                                            }
                                        }
                                    } else {
                                        info!("No matching target_column_key in header: {}", target_key);
                                    }
                                }
                            }
                            info!("brewed_data: {:?}", brewed_data);

                            match store_brewed_csv_data(brewed_data, &header_record, output_path, &year_str, &date_str){
                                Ok(_) => {
                                    info!("CSV data stored successfully for {}", output_path);
                                }
                                Err(e) => {
                                    error!("Error storing CSV data for {}: {}", output_path, e);
                                    return Err(e);
                                }
                            }

                            dt += *duration;
                        }
                        Ok(())
                    }

                // _ if  data_set_base_path.starts_with(protocols::FTP) => {},   // TODO: Implement this!
                // _ if  data_set_base_path.starts_with(protocols::HTTP) => {},  // TODO: Implement this!
                // _ if  data_set_base_path.starts_with(protocols::HTTPS) => {}, // TODO: Implement this!
                _ => {
                    eprintln!("Error: Unknown data_set_pattern");
                    return Err("Error: Unknown data_set_pattern".into());
                }
            }
        }
        _ => {
            eprintln!("Error: Unknown data_set_pattern");
            return Err("Error: Unknown data_set_pattern".into());
        }
    }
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
            info!("This is demand for round_to_decimal_places program");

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
            
            for data_set in data_sets {
                if let Some(data_set_array) = data_set.as_array() {
                    for data_set_object in data_set_array {
                        if let Some(data_set_base_path) = data_set_object.get(DBP_BASE_URL).and_then(|v| v.as_str())
                        {
                            if let Some(pattern_value) =
                            data_set_object.get(DBP_PATTERN).and_then(|v| v.as_str())
                        {
                            match pattern_value {
                                pattern if pattern == data_output_path_pattern => {
                                    if pattern.ends_with(".csv") {
                                        info!("data_set_pattern: {}", pattern);
                                        match brewing_csv_data(pattern, data_set_base_path, &brewing_arguments, output_path, &dt_start, &dt_end, &duration) {
                                            Ok(_) => {
                                                info!("CSV data processed successfully for {}", data_set_base_path);
                                            }
                                            Err(e) => {
                                                error!("Error processing CSV data for {}: {}", data_set_base_path, e);
                                                return Err(e);
                                            }
                                        }
                                    } else {
                                        eprintln!("Error: Unknown data_set_pattern");
                                        return Err("Error: Unknown data_set_pattern".into());
                                    }
                                }
                                _ => {
                                    info!("data_set_pattern: {} does not match data_output_path_pattern: {}", pattern_value, data_output_path_pattern);
                                    return Err("Error: data_set_pattern does not match data_output_path_pattern".into()); 
                                }
                            }
                        } else {
                            eprintln!("Error: DBP_BASE_URL is missing");
                            return Err("Error: DBP_BASE_URL is missing".into());
                        }

                        } else {
                            eprintln!("Error: DBP_PATTERN is missing");
                            return Err("Error: DBP_PATTERN is missing".into());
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
