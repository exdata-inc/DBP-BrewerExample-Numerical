// Standard Library
use std::fs;
use std::path::Path;

// External Library
use chrono::{Local, DateTime, Duration};
use clap::Error;
use csv::{StringRecord, ByteRecord};
use serde_json::{Value, Map};

use json_ld_utils::{update_json_ld, AT_ID};

use crate::protocols;


pub fn mkdir_to_dest(url: &str, dt_start: DateTime<Local>, dt_end: DateTime<Local>, step: Duration) {
  match url {
      _ if url.starts_with(protocols::FILE) => {    // Local File System
          let fs_template_path = url.replace(protocols::FILE, "");
          let fs_dir_path = Path::new(fs_template_path.as_str()).parent().unwrap().to_str().unwrap();
          let mut dt = dt_start;
          while dt <= dt_end {
              // Create Destination Directory
              match fs::create_dir_all(dt.format(fs_dir_path).to_string().as_str()) {
                  Ok(_) => debug!("Directories created successfully (or already exists): {}", dt.format(fs_dir_path).to_string().as_str()),
                  Err(e) => error!("Error creating directories: {}", e),
              };
              dt += step;
          }
      },
      _ if url.starts_with(protocols::FTP) => {},   // TODO: Implement this!
      _ if url.starts_with(protocols::HTTP) => {},  // TODO: Implement this!
      _ if url.starts_with(protocols::HTTPS) => {}, // TODO: Implement this!
      _ => error!("Unknown Protocol!"),
  }
}

pub async fn move_files(org_url: &str, dst_url: &str, dt_start: DateTime<Local>, dt_end: DateTime<Local>, step: Duration) {
  match org_url {
      _ if org_url.starts_with(protocols::FILE) => {    // Origin: Local File System
          match dst_url {
              _ if dst_url.starts_with(protocols::FILE) => {    // Dest: Local File System -> use fs::
                  let fs_org_template_path = org_url.replace(protocols::FILE, "");
                  let fs_dst_template_path = dst_url.replace(protocols::FILE, "");
                  let mut dt = dt_start;
                  while dt <= dt_end {
                      match fs::rename(
                          dt.format(fs_org_template_path.as_str()).to_string().as_str(),
                          dt.format(fs_dst_template_path.as_str()).to_string().as_str()
                      ) {
                          Ok(_) => debug!("File moved successfully: {}", dt.format(fs_dst_template_path.as_str()).to_string().as_str()),
                          Err(e) => warn!("Error moving the file: {} {}", dt.format(fs_org_template_path.as_str()).to_string().as_str(), e),
                      };
                      dt += step;
                  }
              },
              _ if dst_url.starts_with(protocols::FTP) => {},   // TODO: Implement this!
              _ if dst_url.starts_with(protocols::HTTP) => {},  // TODO: Implement this!
              _ if dst_url.starts_with(protocols::HTTPS) => {}, // TODO: Implement this!
              _ => error!("Unknown Protocol!"),
          }
      },
      _ if org_url.starts_with(protocols::FTP) => {},   // TODO: Implement this!
      _ if org_url.starts_with(protocols::HTTP) => {},  // TODO: Implement this!
      _ if org_url.starts_with(protocols::HTTPS) => {}, // TODO: Implement this!
      _ => error!("Unknown Protocol!"),
  }
}

pub async fn update_storing_info(json_ld: &mut Map<String, Value>, dt_start: Option<DateTime<Local>>, dt_end: Option<DateTime<Local>>) {
  if dt_start.is_some() {
    json_ld.remove("dbp:startTime");
    json_ld.insert("dbp:startTime".to_string(), Value::String(dt_start.unwrap().format("%Y-%m-%dT%H:%M:%S%.9f%:z").to_string()));
  }
  if dt_end.is_some() {
    json_ld.remove("dbp:endTime");
    json_ld.insert("dbp:endTime".to_string(), Value::String(dt_end.unwrap().format("%Y-%m-%dT%H:%M:%S%.9f%:z").to_string()));
  }
  let url = json_ld.get(AT_ID).unwrap().as_str().unwrap().clone();
  match update_json_ld(url, json_ld).await {
    Ok(_) => debug!("Successfully updated {}", url),
    Err(e) => error!("Failed to update {} {}", url, e),
  };
}

// pub async fn get_csv_files(org_url: &str, dt_start: DateTime<Local>, dt_end: DateTime<Local>, step: Duration, path_pattern: &str) -> Result<Vec<Vec<String>>, Box<dyn std::error::Error>>{
pub async fn get_csv_files(org_url: &str, dt_start: DateTime<Local>, dt_end: DateTime<Local>, step: Duration, path_pattern: &str) -> Result<Vec<Vec<StringRecord>>, Box<dyn std::error::Error>>{
  match org_url {
    _ if org_url.starts_with(protocols::FILE) => {    // Origin: Local File System
        let fs_org_template_path = org_url.replace(protocols::FILE, "");
        let mut dt = dt_start;
        let mut gathered_csv_data: Vec<Vec<StringRecord>> = Vec::new();
        while dt <= dt_end {
          match path_pattern{
            "%Y/%Y-%m-%d.csv" => {
              let mut csv_data_unit: Vec<StringRecord> = Vec::new();
              let year_str = dt.format("%Y").to_string();
              let date_str = dt.format("%Y-%m-%d").to_string();
              let data_set_path = format!("{}/{}/{}.csv",fs_org_template_path, year_str,date_str);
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
        },
        // _ if org_url.starts_with(protocols::FTP) => {},   // TODO: Implement this!
        // _ if org_url.starts_with(protocols::HTTP) => {},  // TODO: Implement this!
        // _ if org_url.starts_with(protocols::HTTPS) => {}, // TODO: Implement this!
        _ => return Err("Unknown Protocol!".into()),
        
      }
    }