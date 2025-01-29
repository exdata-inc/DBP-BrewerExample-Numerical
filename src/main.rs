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
use serde_json::{json, Value};
use tokio::fs::OpenOptions;
use tokio::io::AsyncWriteExt;
use tokio::sync::RwLock;

// Synerex Library
use synerex_api::api;

use json_ld_utils::{
    scan_json_ld_obj, AT_CONTEXT, AT_ID, AT_TYPE, DBP_BASE_URL, DBP_BREWER_INFO, DBP_BREWER_INPUT,
    DBP_BREWER_OUTPUT_STORE, DBP_BREWING_ARGUMENT, DBP_DATASET, DBP_KEY, DBP_PATTERN,
    DBP_RWD_BREWING_DEMAND, DBP_RWD_BREWING_SUPPLY, DBP_TIME_PERIOD_END, DBP_TIME_PERIOD_START,
    SC_DISTRIBUTION, SC_NAME, SC_VALUE,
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

async fn demand_callback(dm: api::Demand) {
    match dm.demand_name.as_str() {
        DBP_RWD_BREWING_DEMAND => {
            let mut v: serde_json::Value = serde_json::from_str(dm.arg_json.as_str()).unwrap();
            if v[AT_TYPE].as_str().is_none() {
                error!("Unknown Demand Type! {:?}", v);
            }
            match v[AT_TYPE].as_str().unwrap() {
                DBP_RWD_BREWING_DEMAND => {
                    info!("{} Message: {:?}", DBP_RWD_BREWING_DEMAND, v);
                    scan_json_ld_obj(v.as_object_mut().unwrap(), 6, false).await;
                    info!("{} Scanned Message: {:?}", DBP_RWD_BREWING_DEMAND, v);

                    match v[DBP_BREWER_INFO][SC_NAME].as_str().unwrap() {
                        "roundOff" => {
                            info!("This is demand for round_to_decimal_places program");
                            let data_set = v[DBP_BREWER_INPUT][0][DBP_DATASET][SC_DISTRIBUTION][0]
                                .as_object()
                                .unwrap();
                            // println!("data_set: {:?}", data_set);
                            let data_output_path =
                                v[DBP_BREWER_OUTPUT_STORE][DBP_BASE_URL].as_str().unwrap();
                            let data_output_path_pattern =
                                v[DBP_BREWER_OUTPUT_STORE][DBP_PATTERN].as_str().unwrap();
                            println!("data_output_pattern: {:?}", data_output_path_pattern);
                            let mut decimal_place: usize = 1; //?
                            let dt_start: DateTime<Local> = Into::into(
                                DateTime::parse_from_rfc3339(
                                    v[DBP_TIME_PERIOD_START].as_str().unwrap(),
                                )
                                .unwrap(),
                            );
                            let dt_end: DateTime<Local> = Into::into(
                                DateTime::parse_from_rfc3339(
                                    v[DBP_TIME_PERIOD_END].as_str().unwrap(),
                                )
                                .unwrap(),
                            );
                            info!("dbp:time_period_start: {:?}", dt_start);
                            info!("dbp:time_period_end: {:?}", dt_end);
                            let duration = Duration::days(1);
                            let data_set_pattern = data_set[DBP_PATTERN].as_str().unwrap();
                            let mut target_column_value: &str = "";

                            // set brewing argument
                            if let Some(brewing_argument) = v[DBP_BREWING_ARGUMENT].as_array() {
                                for arg in brewing_argument {
                                    if let Some(key) = arg[DBP_KEY].as_str() {
                                        if key == "target_column_key" {
                                            println!("target_column_key is detected");
                                            if let Some(value) = arg[SC_VALUE].as_str() {
                                                target_column_value = value;
                                                println!(
                                                    "target_column_key: {}",
                                                    target_column_value
                                                );
                                            }
                                        } else if key == "decimal_place" {
                                            println!("decimal_place is detected");
                                            if let Some(value) = arg[SC_VALUE].as_i64() {
                                                match TryInto::<usize>::try_into(value) {
                                                    Ok(value_usize) => {
                                                        decimal_place = value_usize;
                                                        println!(
                                                            "decimal_place: {}",
                                                            decimal_place
                                                        );
                                                    }
                                                    Err(_) => {
                                                        eprintln!(
                                                            "Cannot convert negative i64 to usize"
                                                        );
                                                    }
                                                }
                                            }
                                        } else {
                                            println!("This key is not needed");
                                            println!("{}", key);
                                        }
                                    }
                                }
                            }

                            // set needed date
                            let data_set_base_path = data_set[DBP_BASE_URL]
                                .as_str()
                                .unwrap_or_default()
                                .to_string();
                            let year_str = dt_start.format("%Y").to_string();
                            let date_str = dt_start.format("%Y-%m-%d").to_string();
                            // どのデータもヘッダーが同じならこの実装でも良い
                            let data_set_path = format!(
                                "{}/{}/{}.csv",
                                data_set_base_path.replace("file://", ""),
                                year_str,
                                date_str
                            );
                            let mut target_column_index: usize = 0;
                            let csv_header = utils::get_csv_header(&data_set_path).await.unwrap();
                            match utils::get_csv_target_column_index(
                                &data_set_path,
                                target_column_value,
                            )
                            .await
                            {
                                Ok(Some(index)) => {
                                    println!("Column index: {}", index);
                                    target_column_index = index;
                                }
                                Ok(None) => println!("Column not found."),
                                Err(err) => eprintln!("Error: {}", err),
                            }

                            let target_csv = utils::get_csv_files(
                                &data_set_base_path,
                                dt_start,
                                dt_end,
                                duration,
                                data_set_pattern,
                            )
                            .await
                            .unwrap();
                            // println!("target_csv: {:?}", target_csv);

                            match utils::brewing_csv_data(
                                target_csv,
                                target_column_index,
                                decimal_place,
                            )
                            .await
                            {
                                Ok(converted_csv_data) => {
                                    // println!("{:?}", converted_csv_data);
                                    match utils::save_csv_data(
                                        csv_header,
                                        data_output_path,
                                        converted_csv_data,
                                        dt_start,
                                        dt_end,
                                        duration,
                                        data_output_path_pattern,
                                    ) {
                                        Ok(_) => info!("CSV data written successfully"),
                                        _ => eprintln!("File Write Error"),
                                    }
                                }
                                Err(e) => eprintln!("CSVデータの解析エラー: {}", e),
                            }
                        }
                        _ => {
                            println!("This is NOT demand for this program");
                        }
                    }

                    let msg = json!({
                        AT_CONTEXT: { "schema": "https://schema.org/" },
                        AT_ID: "supply_node",
                        AT_TYPE: DBP_RWD_BREWING_SUPPLY,
                        SC_NAME: format!("Supply Message from SubscribeDemand mode node for Demand[{}]", v["schema:identifier"]),
                        "schema:identifier": v["schema:identifier"],
                    }).to_string();
                }
                &_ => {
                    warn!("Ignore Demand: {:?} {:?}", dm.demand_name.as_str(), v);
                }
            }
        }
        &_ => {
            info!(
                "Possibly dbp:RealWorldDataBrewingDemand SelectSupply Message: {:?} {:?}",
                dm.demand_name.as_str(),
                dm
            );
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

    let finish_time = Local::now();
    info!("Finished Program at {}", finish_time.format("%F %T %:z"));
    Ok(())
}
