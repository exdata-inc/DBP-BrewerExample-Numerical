// use serde_json::{json, Result};
use serde_json::{Result};
use std::fs::File;
use std::io::Read;
use serde::{Deserialize, Serialize};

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


fn main()->Result<()> {
    
    // json file path
    let _datainfo1_file_path = "./src/data/datainfo1.json";
    let _databrewer_file_path = "./src/brewer/databrewer.json";
    
    // open json files
    
    let  mut datainfo1_file = File::open(_datainfo1_file_path).expect("cannot open datainfo1 file");
    let  mut databrewer_file = File::open(_databrewer_file_path).expect("cannot open datainfo1 file");
    
    let mut datainfo1_contents = String::new();
    let mut databrewer_contents = String::new();
    datainfo1_file.read_to_string(&mut datainfo1_contents).expect("cannot read json file");
    databrewer_file.read_to_string(&mut databrewer_contents).expect("cannot read json file");
    
    
    // parse json
    // let datainfo1_json:Value = serde_json::from_str(&datainfo1_contents).expect("faild to paese json");
    // let databrewer_json:Value = serde_json::from_str(&databrewer_contents).expect("faild to paese json");
    let dataset: Dataset = serde_json::from_str(&datainfo1_contents).expect("faild to paese json");
    let data = dataset.data;
    
    // for item in data {
    //     println!("{:?}", item.longitude);
    // }

    // // JSONオブジェクトを作成
    // let data = json!({
    //     "name": "John Doe",
    //     "age": 30,
    //     "city": "Tokyo"
    // });


    // // JSONを文字列にシリアライズ
    // let json_str = serde_json::to_string(&data)?;

    // // JSONファイルに書き込み
    // let mut file = File::create("example.json")
    //     .map_err(|err| serde_json::Error::custom(err.to_string()))?;
    // file.write_all(json_str.as_bytes())
    //     .map_err(|err| serde_json::Error::custom(err.to_string()))?;



    for item in data{
        let longitude_value = item.longitude.parse().unwrap();
        let rounded_longitude = round_to_decimal_places(longitude_value, 4);
        println!("{}", rounded_longitude);
    }

    Ok(())
}