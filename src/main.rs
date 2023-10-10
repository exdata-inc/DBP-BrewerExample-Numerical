#[macro_use]
extern crate log;
extern crate env_logger as logger;

// Standard Library
use std::env;
use std::fmt;
use std::sync::Arc;

// Ecternal Library
// use serde_json::{json, Result};
// use serde_json::{Result};
use chrono::Local;
use clap::Parser;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::RwLock;

// Synerex Library
use synerex_api::api;
use synerex_proto;

use json_ld_utils::{scan_json_ld_obj, AT_ID, AT_TYPE, AT_CONTEXT, DBP_BREWER_INPUT, DBP_DATASET, DBP_RWD_BREWING_DEMAND, SC_DISTRIBUTION, SC_NAME, SC_URL, DBP_BREWER_INFO, DBP_BREWING_ARGUMENT, DBP_KEY, DBP_RWD_BREWING_SUPPLY, SC_VALUE};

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
                            println!("This is demand for this program");
                            let data_store = v[DBP_BREWER_INPUT][0][DBP_DATASET][SC_DISTRIBUTION][0].as_object().unwrap();
                            println!("data_store: {:?}", data_store);
                            let mut decimal_place = 0;
                            let mut target_column_value = 0;
                
                            if let Some(brewing_argument) = v[DBP_BREWING_ARGUMENT].as_array() {
                                for arg in brewing_argument {
                                    if let Some(key) = arg[DBP_KEY].as_str() {
                                        if key == "target_column_key" {
                                            if let Some(value) = arg[SC_VALUE].as_str() {
                                                if let Ok(parsed_value) = value.parse::<usize>() {
                                                    target_column_value = parsed_value;
                                                }
                                            }
                                        } else if key == "param1" {
                                            if let Some(value) = arg[SC_VALUE].as_str() {
                                                if let Ok(parsed_value) = value.parse::<usize>() {
                                                    decimal_place = parsed_value;
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            println!("target_column_value : {}", target_column_value);
                            println!("decimal_place : {}", decimal_place);
                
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
                    let sx_res = _sxsv_clt.propose_supply(&sxutil::SupplyOpts{
                        id: 0,
                        target: 0,
                        name: DBP_RWD_BREWING_SUPPLY.to_string(),
                        json: msg.clone(),
                        cdata: api::Content { entity: vec![] },
                    }).await;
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
            info!("Possibly dbp:RealWorldDataBrewingDemand SelectSupply Message: {:?} {:?}", dm.demand_name.as_str(), dm);
            if _sxsv_clt.ni.as_ref().unwrap().read().await.node_state.proposed_supply_index(dm.target_id) != -1 {
                match _sxsv_clt.confirm(dm.id, dm.target_id).await {
                    Ok(_) => {
                        info!("Confirmed!");
                    },
                    Err(err) => {
                        info!("Error: {:?}", err);
                    },
                };
            } else {
                info!("unmatch id. dm.target_id:{}", dm.target_id);
            }
        }
    }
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

    let dmcb: sxutil::DemandHandler = Box::pin(|sxsv_clt, dm| {
        Box::pin(demand_callback(sxsv_clt, dm))
    });

    let _loop_flag = sxutil::simple_subscribe_demand(
        Arc::clone(&*SX_SERVICE_CLIENT.get().unwrap()),
        dmcb,
    );

    loop {
        tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
    }

    let finish_time = Local::now();
    info!("Finished Program at {}", finish_time.format("%F %T %:z"));
    Ok(())
}
