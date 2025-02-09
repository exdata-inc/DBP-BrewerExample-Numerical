// Standard Library
use std::fs;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;

// External Library
use chrono::{DateTime, Duration, Local};
use clap::Error;
use csv::{ByteRecord, StringRecord};
use json_ld_utils::DBP_BREWER_INPUT;
use json_ld_utils::SC_DATASET;
use json_ld_utils::SC_DISTRIBUTION;
use serde_json::{Map, Value};

use json_ld_utils::{update_json_ld, AT_ID};

use crate::data_brewer_micro;
use crate::protocols;

pub fn mkdir_to_dest(
    url: &str,
    dt_start: DateTime<Local>,
    dt_end: DateTime<Local>,
    step: Duration,
) {
    match url {
        _ if url.starts_with(protocols::FILE) => {
            // Local File System
            let fs_template_path = url.replace(protocols::FILE, "");
            let fs_dir_path = Path::new(fs_template_path.as_str())
                .parent()
                .unwrap()
                .to_str()
                .unwrap();
            let mut dt = dt_start;
            while dt <= dt_end {
                // Create Destination Directory
                match fs::create_dir_all(dt.format(fs_dir_path).to_string().as_str()) {
                    Ok(_) => debug!(
                        "Directories created successfully (or already exists): {}",
                        dt.format(fs_dir_path).to_string().as_str()
                    ),
                    Err(e) => error!("Error creating directories: {}", e),
                };
                dt += step;
            }
        }
        _ if url.starts_with(protocols::FTP) => {} // TODO: Implement this!
        _ if url.starts_with(protocols::HTTP) => {} // TODO: Implement this!
        _ if url.starts_with(protocols::HTTPS) => {} // TODO: Implement this!
        _ => error!("Unknown Protocol!"),
    }
}

pub async fn move_files(
    org_url: &str,
    dst_url: &str,
    dt_start: DateTime<Local>,
    dt_end: DateTime<Local>,
    step: Duration,
) {
    match org_url {
        _ if org_url.starts_with(protocols::FILE) => {
            // Origin: Local File System
            match dst_url {
                _ if dst_url.starts_with(protocols::FILE) => {
                    // Dest: Local File System -> use fs::
                    let fs_org_template_path = org_url.replace(protocols::FILE, "");
                    let fs_dst_template_path = dst_url.replace(protocols::FILE, "");
                    let mut dt = dt_start;
                    while dt <= dt_end {
                        match fs::rename(
                            dt.format(fs_org_template_path.as_str())
                                .to_string()
                                .as_str(),
                            dt.format(fs_dst_template_path.as_str())
                                .to_string()
                                .as_str(),
                        ) {
                            Ok(_) => debug!(
                                "File moved successfully: {}",
                                dt.format(fs_dst_template_path.as_str())
                                    .to_string()
                                    .as_str()
                            ),
                            Err(e) => warn!(
                                "Error moving the file: {} {}",
                                dt.format(fs_org_template_path.as_str())
                                    .to_string()
                                    .as_str(),
                                e
                            ),
                        };
                        dt += step;
                    }
                }
                _ if dst_url.starts_with(protocols::FTP) => {} // TODO: Implement this!
                _ if dst_url.starts_with(protocols::HTTP) => {} // TODO: Implement this!
                _ if dst_url.starts_with(protocols::HTTPS) => {} // TODO: Implement this!
                _ => error!("Unknown Protocol!"),
            }
        }
        _ if org_url.starts_with(protocols::FTP) => {} // TODO: Implement this!
        _ if org_url.starts_with(protocols::HTTP) => {} // TODO: Implement this!
        _ if org_url.starts_with(protocols::HTTPS) => {} // TODO: Implement this!
        _ => error!("Unknown Protocol!"),
    }
}

pub async fn update_storing_info(
    json_ld: &mut Map<String, Value>,
    dt_start: Option<DateTime<Local>>,
    dt_end: Option<DateTime<Local>>,
) {
    if dt_start.is_some() {
        json_ld.remove("dbp:startTime");
        json_ld.insert(
            "dbp:startTime".to_string(),
            Value::String(
                dt_start
                    .unwrap()
                    .format("%Y-%m-%dT%H:%M:%S%.9f%:z")
                    .to_string(),
            ),
        );
    }
    if dt_end.is_some() {
        json_ld.remove("dbp:endTime");
        json_ld.insert(
            "dbp:endTime".to_string(),
            Value::String(
                dt_end
                    .unwrap()
                    .format("%Y-%m-%dT%H:%M:%S%.9f%:z")
                    .to_string(),
            ),
        );
    }
    let url = json_ld.get(AT_ID).unwrap().as_str().unwrap().clone();
    match update_json_ld(url, json_ld).await {
        Ok(_) => debug!("Successfully updated {}", url),
        Err(e) => error!("Failed to update {} {}", url, e),
    };
}

// pub async fn get_csv_files(org_url: &str, dt_start: DateTime<Local>, dt_end: DateTime<Local>, step: Duration, path_pattern: &str) -> Result<Vec<Vec<String>>, Box<dyn std::error::Error>>{
pub async fn get_csv_files(
    org_url: &str,
    dt_start: DateTime<Local>,
    dt_end: DateTime<Local>,
    step: Duration,
    path_pattern: &str,
) -> Result<Vec<Vec<StringRecord>>, Box<dyn std::error::Error>> {
    match org_url {
        _ if org_url.starts_with(protocols::FILE) => {
            // Origin: Local File System
            let fs_org_template_path = org_url.replace(protocols::FILE, "");
            let mut dt = dt_start;
            let mut gathered_csv_data: Vec<Vec<StringRecord>> = Vec::new();
            while dt <= dt_end {
                match path_pattern {
                    "%Y/%Y-%m-%d.csv" => {
                        let mut csv_data_unit: Vec<StringRecord> = Vec::new();
                        let year_str = dt.format("%Y").to_string();
                        let date_str = dt.format("%Y-%m-%d").to_string();
                        let data_set_path =
                            format!("{}/{}/{}.csv", fs_org_template_path, year_str, date_str);
                        let file = std::fs::File::open(data_set_path)?;
                        let mut csv_reader = csv::ReaderBuilder::new().from_reader(file);
                        for result in csv_reader.records() {
                            let record = result?;
                            csv_data_unit.push(record);
                        }
                        gathered_csv_data.push(csv_data_unit);
                        dt += step;
                    }
                    _ => return Err("unknown path pattern".into()),
                }
            }

            if gathered_csv_data.is_empty() {
                return Err("No data found for the specified column".into());
            } else {
                return Ok(gathered_csv_data);
            }
        }
        // _ if org_url.starts_with(protocols::FTP) => {},   // TODO: Implement this!
        // _ if org_url.starts_with(protocols::HTTP) => {},  // TODO: Implement this!
        // _ if org_url.starts_with(protocols::HTTPS) => {}, // TODO: Implement this!
        _ => return Err("Unknown Protocol!".into()),
    }
}

pub fn save_csv_data(
    header: StringRecord,
    store_path: &str,
    csv_body: Vec<Vec<Vec<String>>>,
    dt_start: DateTime<Local>,
    dt_end: DateTime<Local>,
    step: Duration,
    path_pattern: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    match store_path {
        _ if store_path.starts_with(protocols::FILE) => {
            // Origin: Local File System
            let fs_org_template_path = store_path.replace(protocols::FILE, "");
            match path_pattern {
                "%Y/%Y-%m-%d.csv" => {
                    let mut dt = dt_start;
                    for csv_data_unit in csv_body {
                        let year_str = dt.format("%Y").to_string();
                        let date_str = dt.format("%Y-%m-%d").to_string();
                        let data_set_path =
                            format!("{}{}/{}.csv", fs_org_template_path, year_str, date_str);
                        println!("file path: {}", data_set_path);
                        // CSV形式の文字列に変換
                        let csv_body_string: String = csv_data_unit
                            .iter()
                            .map(|row| row.join(","))
                            .collect::<Vec<String>>()
                            .join("\n");

                        let mut csv_header_vec: Vec<&str> = Vec::new();
                        for header_unit in &header {
                            csv_header_vec.push(header_unit);
                        }

                        let mut csv_header = csv_header_vec.join(",");
                        csv_header.push_str("\n");

                        let csv_string = format!("{}{}", csv_header, csv_body_string);

                        // ファイルパスをPathBufに変換
                        let parent_path_buf = PathBuf::from(data_set_path.clone());
                        let parent_path: &str = {
                            if let Some(parent) = parent_path_buf.parent() {
                                parent.to_str().unwrap_or("")
                            } else {
                                ""
                            }
                        };

                        println!("parent_path: {}", parent_path);
                        match fs::create_dir_all(parent_path) {
                            Ok(_) => println!(
                                "Directories created successfully (or already exist): {}",
                                parent_path
                            ),
                            Err(e) => error!("Error creating directories: {}", e),
                        };

                        let mut file = File::create(data_set_path)?;
                        // let mut file = File::create("chincha.csv")?;
                        // let mut file = File::create("/home/chincha/nict-dbp/nagoya_weather/2023/2023-04-02.csv")?;

                        let _ = file.write_all(csv_string.as_bytes())?;

                        dt += step;
                    }

                    Ok(())
                }
                _ => return Err("unknown path pattern".into()),
            }
        }
        // _ if org_url.starts_with(protocols::FTP) => {},   // TODO: Implement this!
        // _ if org_url.starts_with(protocols::HTTP) => {},  // TODO: Implement this!
        // _ if org_url.starts_with(protocols::HTTPS) => {}, // TODO: Implement this!
        _ => return Err("Unknown Protocol!".into()),
    }
}

pub async fn brewing_csv_data(
    csv_data: Vec<Vec<StringRecord>>,
    column_index: usize,
    decimal_place: usize,
) -> Result<Vec<Vec<Vec<String>>>, Box<dyn std::error::Error>> {
    let mut converted_string_data: Vec<Vec<Vec<String>>> = Vec::new();
    for csv_data_unit in csv_data {
        let mut row_data: Vec<Vec<String>> = Vec::new();
        for record in csv_data_unit {
            let mut row_data_unit: Vec<String> = Vec::new();
            for (index, element) in record.iter().enumerate() {
                let rounded_data;
                if index == column_index {
                    rounded_data = data_brewer_micro::round_to_decimal_places(
                        element.parse().unwrap(),
                        decimal_place,
                    );
                    row_data_unit.push(rounded_data.to_string());
                } else {
                    row_data_unit.push(element.to_owned());
                }
            }
            row_data.push(row_data_unit);
        }
        converted_string_data.push(row_data);
    }

    if converted_string_data.is_empty() {
        return Err("No data found for the specified column".into());
    } else {
        return Ok(converted_string_data);
    }
}

pub async fn get_csv_header(file_path: &str) -> Result<StringRecord, Box<dyn std::error::Error>> {
    let file = std::fs::File::open(file_path)?;
    let mut csv_reader = csv::ReaderBuilder::new().from_reader(file);
    let header_record = csv_reader.headers()?.clone();
    Ok(header_record)
}

pub async fn get_csv_target_column_index(
    file_path: &str,
    column_name: &str,
) -> Result<Option<usize>, Box<dyn std::error::Error>> {
    // ヘッダーを取得
    let header_record = get_csv_header(file_path).await?;
    info!("Header: {:?}", header_record);
    let target_column_index: Option<usize> =
        header_record.iter().position(|field| field == column_name);

    Ok(target_column_index)
}

pub fn extract_data_sets(
    loaded_json_ld: &Map<String, Value>,
) -> Result<Vec<Value>, Box<dyn std::error::Error>> {
    let base_array = loaded_json_ld
        .get(DBP_BREWER_INPUT)
        .and_then(|v| v.as_array())
        .ok_or("Failed to get DBP_BREWER_INPUT array")?;

    let mut data_sets = Vec::new();

    for element in base_array {
        if let Some(dataset_object) = element.get(SC_DATASET).and_then(|v| v.as_object()) {
            if let Some(distribution_array) = dataset_object.get(SC_DISTRIBUTION) {
                data_sets.push(distribution_array.clone());
            }
        }
    }

    Ok(data_sets)
}

pub fn create_csv_data(csv_data_unit: Vec<Vec<String>>, header: &StringRecord)-> String{
    let csv_body_string: String = csv_data_unit
    .iter()
    .map(|row| row.join(","))
    .collect::<Vec<String>>()
    .join("\n");

    let mut csv_header_vec:Vec<&str> = Vec::new();
    for header_unit in header.iter(){
        csv_header_vec.push(header_unit);
    }

    let mut csv_header = csv_header_vec.join(",");
    csv_header.push_str("\n");

    let csv_string =  format!("{}{}", csv_header, csv_body_string);
    csv_string
}
