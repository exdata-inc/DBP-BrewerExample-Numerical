#[macro_use]
extern crate log;
extern crate env_logger as logger;

// use serde_json::{json, Result};

// use serde_json::{Result};
use std::fs::File;
use std::io::Read;
use log::Record;
use prost_types::{SourceContext, field};
use std::error::Error;

use serde::{Deserialize, Serialize};
use clap::Parser;
use serde_json::Value;

mod data_brewer_micro;

mod json_ld_loader;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    // #[arg(short = 'j', long = "json_ld", value_name = "RealWorldDataset JSON-LD List API URL", default_value = "https://dev-rwdb.srv.exdata.co.jp/api/v0/dataset/1/?format=json")]
    #[arg(short = 'j', long = "json_ld", value_name = "RealWorldDataset JSON-LD List API URL", default_value = "http://192.168.207.235:12342/test.csv")]
    json_ld: String,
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

async fn fetch_csv_data(url:String) -> Result<String, Box<dyn Error>>{
    let contents = reqwest::get(url.as_str()).await?;

    if !contents.status().is_success(){
        return Err("Request failed with a non-success status".into());
    }

    let csv_text = contents.text().await?;

    Ok(csv_text)

}

async fn parse_csv_data(csv_text: String, column_index: usize) -> Result<Vec<Vec<String>>, Box<dyn Error>>{
    let mut rdr = csv::ReaderBuilder::new().has_headers(true).from_reader(csv_text.as_bytes());
    // let mut column_data = Vec::new();

    let mut converted_string_data : Vec<Vec<String>> = Vec::new();

    // let mut rows = rdr.records().collect::<Result<Vec<_>, _>>()?;
    // let mut csv_string = String::new();

    // for record in rows{
    //     for (index, element) in record.iter().enumerate(){
    //         if index == column_index{
    //             let rounded_data = data_brewer_micro::round_to_decimal_places(element.parse().unwrap(), 2);
    //         }
    //     }

    //     let row_str = record.iter().map(|field| field.to_string()).collect().join(",");
    //     csv_string.push_str(&row_str);
    //     csv_string.push('\n');
    // }

    // if csv_string.is_empty(){
    //     return Err("No data found for the specified column".into());
    // } else {
    //     Ok(csv_string)
    // }
    
    
    for result in rdr.records() {
        let record = result?;
        let mut rounded_data;
        let mut column_data = Vec::new();

        for (index, element) in record.iter().enumerate(){
            if index == column_index{
                rounded_data = data_brewer_micro::round_to_decimal_places(element.parse().unwrap(), 2);
                column_data.push(rounded_data.to_string());
            }    
            else{
                column_data.push(element.to_owned());
            }
        }

        converted_string_data.push(column_data);
        
    }

    if converted_string_data.is_empty() {
        return Err("No data found for the specified column".into());
    } else {
        return Ok(converted_string_data);
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // get request
    
    let args = Args::parse();
    let url = args.json_ld;

    // match fetch_json_data(url).await {
    //     Ok(json_data) => {
    //         if let Some(obj) = json_data.as_object() {
    //             for key in obj.keys(){
    //                 println!("Key: {}", key);
    //             }
    //             for value in obj.values(){
    //                 println!("Value: {}", value);
    //             }
    //         }
    //     }
    //     Err(err) => eprintln!("Error : {}", err),
    // }

    // url叩いて持ってきたcsvファイルをとりあえず表示してみるか
    match fetch_csv_data(url).await {
        Ok(csv_text) => {
            // 2列目を取り出す例
            // println!("{}", csv_text);
            match parse_csv_data(csv_text, 2).await {
                Ok(converted_csv_data) => {
                    for row in converted_csv_data {
                        println!("{:?}", row);
                    }
                }
                Err(e) => eprintln!("CSVデータの解析エラー: {}", e),
            }
        }
        Err(e) => eprintln!("CSVデータの取得エラー: {}", e),
    }    


    Ok(())

    
}