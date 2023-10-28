#[macro_use]
extern crate log;
extern crate env_logger as logger;

// Standard Library
use std::env;
use std::fmt;
use std::fs;
use std::sync::Arc;
use csv::{StringRecord, ByteRecord};
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;


// Ecternal Library
// use serde_json::{json, Result};
// use serde_json::{Result};
use chrono::{DateTime, Local, Duration, NaiveDateTime, Utc};
use clap::Parser;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::RwLock;
use tokio::io::AsyncWriteExt;
use tokio::fs::OpenOptions;

// Synerex Library
use synerex_api::api;
use synerex_proto;

use json_ld_utils::{
    scan_json_ld_obj, AT_CONTEXT, AT_ID, AT_TYPE, DBP_BASE_URL, DBP_BREWER_INFO, DBP_BREWER_INPUT,
    DBP_BREWING_ARGUMENT, DBP_DATASET, DBP_KEY, DBP_RWD_BREWING_DEMAND, DBP_RWD_BREWING_SUPPLY,
    DBP_TIME_PERIOD_END, DBP_TIME_PERIOD_START, SC_DISTRIBUTION, SC_NAME, SC_URL, SC_VALUE, DBP_PATTERN,
    DBP_BREWER_OUTPUT_STORE,
};

mod protocols;
mod utils;

mod data_brewer_micro;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    #[arg(
        short = 'n',
        long = "node_addr",
        value_name = "Node Server Address",
        default_value = "localhost:9990"
    )]
    node_addr: String,
    #[arg(
        short = 's',
        long = "sx_addr",
        value_name = "Synerex Server Address",
        default_value = "use_default"
    )]
    sx_addr: String,
    // #[arg(short = 'j', long = "json_ld", value_name = "RealWorldDataset JSON-LD List API URL", default_value = "https://dev-rwdb.srv.exdata.co.jp/api/v0/dataset/1/?format=json")]
    #[arg(
        short = 'j',
        long = "json_ld",
        value_name = "RealWorldDataset JSON-LD List API URL",
        default_value = "http://192.168.207.235:12342/test.csv"
    )]
    json_ld: String,
    #[arg(
        short = 'm',
        long = "mode",
        value_name = "Synerex Provider Mode",
        default_value = "subscribe"
    )]
    mode: String,
    #[arg(
        short = 'l',
        long = "log_level",
        value_name = "Log Level (ERROR, INFO, DEBUG)",
        default_value = "INFO"
    )]
    log_level: String,
}

// #[derive(Debug)]
// struct BoxedError(Box<dyn std::error::Error + Send>);

// impl Error for BoxedError {}

#[derive(Debug)]
struct MyError(Box<dyn std::error::Error + Send>);

// 新しいエラー型をFromトレイトを用いて生成する方法を実装します。
impl From<reqwest::Error> for MyError {
    fn from(error: reqwest::Error) -> Self {
        MyError(Box::new(error) as Box<dyn std::error::Error + Send>)
    }
}

impl From<String> for MyError {
    fn from(error_msg: String) -> Self {
        MyError(Box::new(std::io::Error::new(
            std::io::ErrorKind::Other,
            error_msg,
        )))
    }
}

impl fmt::Display for MyError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.0)
    }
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

static SX_ADDR: once_cell::sync::OnceCell<String> = once_cell::sync::OnceCell::new();
static SX_SERVICE_CLIENT: async_once_cell::OnceCell<Arc<RwLock<sxutil::SXServiceClient>>> =
    async_once_cell::OnceCell::new();

async fn subscribe_mbus(
    mbus_id: u64,
    mbcb: fn(&sxutil::SXServiceClient, api::MbusMsg),
    client_id: u64,
) {
    info!(
        "Start Subscribing Mbus... mbus_id:{} self.id:{}",
        mbus_id, client_id
    );
    SX_SERVICE_CLIENT
        .get()
        .unwrap()
        .read()
        .await
        .subscribe_mbus(mbus_id, mbcb)
        .await;
}

fn mbus_callback_subscriber(_sxsv_clt: &sxutil::SXServiceClient, mmsg: api::MbusMsg) {
    info!("Received: {:?}", mmsg);
}

async fn demand_callback(_sxsv_clt: &sxutil::SXServiceClient, dm: api::Demand) {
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
                            let data_output_path = v[DBP_BREWER_OUTPUT_STORE][DBP_BASE_URL].as_str().unwrap();
                            let data_output_path_pattern = v[DBP_BREWER_OUTPUT_STORE][DBP_PATTERN].as_str().unwrap();
                            println!("data_output_pattern: {:?}", data_output_path_pattern);
                            let mut decimal_place: usize = 1; //?
                            let dt_start:DateTime<Local>= Into::into(DateTime::parse_from_rfc3339(v[DBP_TIME_PERIOD_START].as_str().unwrap()).unwrap());
                            let dt_end: DateTime<Local> = Into::into( DateTime::parse_from_rfc3339(v[DBP_TIME_PERIOD_END].as_str().unwrap()).unwrap());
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
                                                        eprintln!("Cannot convert negative i64 to usize");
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

                            // 必要なcsvdataの範囲を指定


                            // set needed date
                            let data_set_base_path = data_set[DBP_BASE_URL].as_str().unwrap_or_default().to_string();
                            let year_str = dt_start.format("%Y").to_string();
                            let date_str = dt_start.format("%Y-%m-%d").to_string();
                            // どのデータもヘッダーが同じならこの実装でも良い
                            let data_set_path = format!("{}/{}/{}.csv",data_set_base_path.replace("file://", ""),year_str, date_str);
                            let mut target_column_index: usize = 0;
                            let csv_header = get_csv_header(&data_set_path).await.unwrap();
                            match get_csv_target_column_index(&data_set_path, target_column_value).await
                            {
                                Ok(Some(index)) => {
                                    println!("Column index: {}", index);
                                    target_column_index = index;
                                }
                                Ok(None) => println!("Column not found."),
                                Err(err) => eprintln!("Error: {}", err),
                            }

                            let target_csv = utils::get_csv_files(&data_set_base_path, dt_start, dt_end, duration, data_set_pattern).await.unwrap();
                            // println!("target_csv: {:?}", target_csv);

                            match brewing_csv_data(target_csv, target_column_index, decimal_place).await {
                                Ok(converted_csv_data) => {
                                    // println!("{:?}", converted_csv_data);
                                    match save_csv_data(csv_header, data_output_path, converted_csv_data, dt_start, dt_end, duration, data_output_path_pattern){
                                        Ok(_) => info!("CSV data written successfully"),
                                        _ => eprintln!("File Write Error"),
                                    }
                                }
                                Err(e) => eprintln!("CSVデータの解析エラー: {}", e),
                            }

                            // println!("target_column_value : {}", target_column_value);
                            // println!("decimal_place : {}", decimal_place);

                            // match fetch_csv_data(url).await {
                            //     Ok(csv_text) => {
                            //         // println!("csv_text : {}", csv_text);
                            //         match parse_csv_data(csv_text, target_column_value, decimal_place).await {
                            //             Ok(converted_csv_data) => {
                            //                 for row in converted_csv_data {
                            //                     println!("{:?}", row);
                            //                 }
                            //             }
                            //             Err(e) => eprintln!("CSVデータの解析エラー: {}", e),
                            //         }
                            //     }
                            //     Err(e) => eprintln!("CSVデータの取得エラー: {}", e),
                            // }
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
                    let sx_res = _sxsv_clt
                        .propose_supply(&sxutil::SupplyOpts {
                            id: 0,
                            target: 0,
                            name: DBP_RWD_BREWING_SUPPLY.to_string(),
                            json: msg.clone(),
                            cdata: api::Content { entity: vec![] },
                        })
                        .await;
                    if sx_res > 0 {
                        info!("Sent ProposeSupply msg, len: {}, id: {}", msg.len(), sx_res);
                    } else {
                        error!("Failed to send ProposeSupply msg");
                    }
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
            let idx = _sxsv_clt
                .ni
                .as_ref()
                .unwrap()
                .read()
                .await
                .node_state
                .proposed_supply_index(dm.target_id);
            if idx != -1 {
                let mut confirm_result = false;
                match _sxsv_clt.confirm(dm.id, dm.target_id).await {
                    Ok(_) => {
                        info!("Confirmed!");
                        confirm_result = true;
                    }
                    Err(err) => {
                        info!("Error: {:?}", err);
                    }
                };
                if confirm_result {
                    let client_id = _sxsv_clt.client_id;
                    let idx: usize = idx as usize;
                    let a = &_sxsv_clt
                        .ni
                        .as_ref()
                        .unwrap()
                        .read()
                        .await
                        .node_state
                        .proposed_supply[idx];
                    println!("{:?}", a);
                    tokio::spawn(subscribe_mbus(
                        dm.mbus_id,
                        mbus_callback_subscriber,
                        client_id,
                    ));
                    info!(
                        "Sending Mbus msg... mbus_id:{}, self.id:{}, target:{}",
                        dm.mbus_id, client_id, dm.sender_id
                    );
                    _sxsv_clt
                        .send_mbus_msg(
                            dm.mbus_id,
                            api::MbusMsg {
                                msg_id: 0,    // automatically filled
                                sender_id: 0, // automatically filled
                                target_id: 0,
                                mbus_id: dm.mbus_id,
                                msg_type: 0,
                                msg_info: "data".to_string(),
                                arg_json: "".to_string(),
                                cdata: Some(api::Content {
                                    entity: vec![3, 4, 5],
                                }),
                            },
                        )
                        .await;
                    info!("Sent Mbus msg!");
                }
            } else {
                info!("unmatch id. dm.target_id:{}", dm.target_id);
            }
        }
    }
}

fn save_csv_data(header: StringRecord, store_path: &str, csv_body: Vec<Vec<Vec<String>>>, dt_start: DateTime<Local>, dt_end: DateTime<Local>, step: Duration, path_pattern: &str) -> Result<(), Box<dyn std::error::Error>>{
    match store_path {
        _ if store_path.starts_with(protocols::FILE) => {    // Origin: Local File System
            let fs_org_template_path = store_path.replace(protocols::FILE, "");
            match path_pattern{
                "%Y/%Y-%m-%d.csv" => {
                    let mut dt = dt_start;
                    for csv_data_unit in csv_body{
                        let year_str = dt.format("%Y").to_string();
                        let date_str = dt.format("%Y-%m-%d").to_string();
                        let data_set_path = format!("{}{}/{}.csv",fs_org_template_path, year_str,date_str);
                        println!("file path: {}", data_set_path);
                        // CSV形式の文字列に変換
                        let csv_body_string: String = csv_data_unit
                        .iter()
                        .map(|row| row.join(","))
                        .collect::<Vec<String>>()
                        .join("\n");

                        let mut csv_header_vec:Vec<&str> = Vec::new();
                        for header_unit in &header{
                            csv_header_vec.push(header_unit);
                        }

                        let mut csv_header = csv_header_vec.join(",");
                        csv_header.push_str("\n");

                        let csv_string =  format!("{}{}", csv_header, csv_body_string);

                    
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
                            Ok(_) => println!("Directories created successfully (or already exist): {}", parent_path),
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
            },
            // _ if org_url.starts_with(protocols::FTP) => {},   // TODO: Implement this!
            // _ if org_url.starts_with(protocols::HTTP) => {},  // TODO: Implement this!
            // _ if org_url.starts_with(protocols::HTTPS) => {}, // TODO: Implement this!
            _ => return Err("Unknown Protocol!".into()),
            
          }
}

async fn brewing_csv_data(csv_data: Vec<Vec<StringRecord>>, column_index: usize, decimal_place: usize,) -> Result<Vec<Vec<Vec<String>>>, Box<dyn std::error::Error>> {
    let mut converted_string_data: Vec<Vec<Vec<String>>> = Vec::new();
    for csv_data_unit in csv_data{
        let mut row_data: Vec<Vec<String>> = Vec::new();
        for record in csv_data_unit {
            let mut row_data_unit: Vec<String> = Vec::new();
            for (index, element) in record.iter().enumerate() {
                let rounded_data;
                if index == column_index {
                    rounded_data = data_brewer_micro::round_to_decimal_places(element.parse().unwrap(), decimal_place);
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

async fn get_csv_header(file_path: &str) -> Result<StringRecord, Box<dyn std::error::Error>> {
    let file = std::fs::File::open(file_path)?;
    let mut csv_reader = csv::ReaderBuilder::new().from_reader(file);
    let header_record = csv_reader.headers()?.clone();
    Ok(header_record)
}

async fn get_csv_target_column_index(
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

async fn fetch_json_data(url: &str) -> Result<Value, Box<dyn std::error::Error>> {
    let contents = reqwest::get(url).await?;

    if !contents.status().is_success() {
        return Err("Request failed with a non-success status".into());
    }

    let json_text = contents.text().await?;
    let json_data: Value = serde_json::from_str(&json_text)?;

    Ok(json_data)
}
async fn fetch_csv_data(url: &str) -> Result<String, MyError> {
    // let contents = reqwest::get(url).await?;
    let contents = match reqwest::get(url).await {
        Ok(response) => response,
        Err(err) => return Err(MyError::from(err)),
    };

    if !contents.status().is_success() {
        let status_code = contents.status();
        let error_msg = format!("Request failed with status code: {}", status_code);
        return Err(MyError::from(error_msg));
    }

    let csv_text = match contents.text().await {
        Ok(text) => text,
        Err(err) => return Err(MyError::from(err)),
    };

    Ok(csv_text)
}

async fn parse_csv_data(
    csv_text: String,
    column_index: usize,
    decimal_place: usize,
) -> Result<Vec<Vec<String>>, Box<dyn std::error::Error>> {
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_reader(csv_text.as_bytes());

    let mut converted_string_data: Vec<Vec<String>> = Vec::new();

    for result in rdr.records() {
        let record = result?;
        let mut rounded_data;
        let mut column_data = Vec::new();

        for (index, element) in record.iter().enumerate() {
            if index == column_index {
                rounded_data = data_brewer_micro::round_to_decimal_places(
                    element.parse().unwrap(),
                    decimal_place,
                );
                column_data.push(rounded_data.to_string());
            } else {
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
    env::set_var("RUST_LOG", args.log_level);
    logger::init();

    let start_time = Local::now();
    info!("Started Program at {}", start_time.format("%F %T %:z"));

    debug!(
        "Using Synerex Config: Node: {}, Synerex: {}",
        args.node_addr, args.sx_addr
    );

    // Set your target channel types and nm here.
    let channel_types = vec![synerex_proto::JSON_DATA_SVC];
    let nm = String::from(format!("BrewerTemp:{}", args.mode));

    // Register node and acquire Synerex server address.
    let sx_addr = match sxutil::register_node(
        String::from("http://") + args.node_addr.as_str(),
        nm.clone(),
        channel_types,
        None,
    )
    .await
    {
        Ok(srv) => {
            tokio::spawn(sxutil::start_keep_alive_with_cmd(None));
            if args.sx_addr != "use_default" {
                args.sx_addr
            } else {
                srv
            }
        }
        Err(err) => {
            error!("Failed to connect Synerex-Node server. {}", err);
            err
        }
    };
    let set_result = SX_ADDR.set(sx_addr);
    debug!("SX_ADDR: {:?} ({:?})", SX_ADDR.get(), set_result);

    // Connect to Synerex server.
    let client =
        sxutil::grpc_connect_server(String::from("http://") + SX_ADDR.get().unwrap().as_str())
            .await; // sxServerAddress
    debug!(
        "SXSynerexClient: {:?} {}",
        client,
        SX_ADDR.get().unwrap().as_str()
    );
    if client.is_none() {
        error!("Failed to connect Synerex server.");
        std::process::exit(1);
    }

    // Initialize Synerex service client.
    let arg_json = String::from(format!("{{{}}}", nm));
    SX_SERVICE_CLIENT
        .get_or_init(async {
            let sx_service_client = sxutil::new_sx_service_client(
                client.unwrap(),
                synerex_proto::JSON_DATA_SVC,
                arg_json,
            )
            .await;
            Arc::new(RwLock::from(sx_service_client))
        })
        .await;
    debug!(
        "SXServiceClient: {:?}",
        SX_SERVICE_CLIENT.get().unwrap().read().await
    );

    let dmcb: sxutil::DemandHandler =
        Box::pin(|sxsv_clt, dm| Box::pin(demand_callback(sxsv_clt, dm)));

    let _loop_flag =
        sxutil::simple_subscribe_demand(Arc::clone(&*SX_SERVICE_CLIENT.get().unwrap()), dmcb);

    loop {
        tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
    }

    let finish_time = Local::now();
    info!("Finished Program at {}", finish_time.format("%F %T %:z"));
    Ok(())
}
