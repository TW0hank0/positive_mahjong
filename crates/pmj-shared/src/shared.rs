// SPDX-License-Identifier: AGPL-3.0-only
// 版權所有 (C) 2026 TW0hank0
//
// 本檔案屬於 positive_mahjong 專案的一部分。
// 專案儲存庫：https://gitlab.com/TW0hank0/positive_mahjong
//
// 本程式為自由軟體：您可以根據自由軟體基金會發佈的 GNU Affero 通用公共授權條款
// 第 3 版（僅此版本）重新發佈及/或修改本程式。
//
// 本程式的發佈是希望它能發揮功用，但不提供任何擔保；
// 甚至沒有隱含的適銷性或特定目的適用性擔保。詳見 GNU Affero 通用公共授權條款。
//
// 您應該已經收到一份 GNU Affero 通用公共授權條款副本。
// 如果沒有，請參見 <https://www.gnu.org/licenses/>。

//! 通用資料

use std::{env, fmt, fs, sync::{Arc, RwLock}, thread, time};

use positive_tool_rs;
use serde;
use tracing::{debug, error};
use tracing_appender;

pub const PROJECT_NAME: &str = "positive_mahjong";
pub const PROJECT_VERSION: &str = env!("CARGO_PKG_VERSION");

pub const ICON_PNG_BYTES: &[u8] = include_bytes!("../../../assets/icon/icon.png");
pub const ICON_SVG_BYTES: &[u8] = include_bytes!("../../../assets/icon/icon.svg");

pub const FONT_NOTO_SANS_REG_BYTES: &[u8] =
    include_bytes!("../../../assets/Noto_Sans_TC/static/NotoSansTC-Regular.ttf");
pub const FONT_MATERIAL_SYMBOLS_OUTLINED_BYTES: &[u8] = include_bytes!(
    "../../../assets/material_symbols/MaterialSymbolsOutlined[FILL,GRAD,opsz,wght].ttf"
);

pub const LICENSE_TEXT: &str = include_str!("../../../LICENSE.txt");

pub const SERVER_PORT: u16 = 6060;
pub const DEFAULT_GAMEMODE: GameModes = GameModes::V2Better;

#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct ClientConnectRequestType {
    /// 需為 `positive_mahjong`
    /// 否則會拒絕
    /// TODO: 一個更好的做法
    pub app_name: String,
    /// 無限制
    pub client: String,
}

#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct ServerConnectResponceType {
    pub gamemode: GameModes,
    pub player_id: Option<u8>,
    pub too_many_player: bool,
}

#[derive(Debug, serde::Deserialize, serde::Serialize, Clone)]
pub enum GameModes {
    Base,
    V1Simple,
    V2Better,
}

impl fmt::Display for GameModes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Base => "Base",
            Self::V1Simple => "V1Simple",
            Self::V2Better => "V2Better",
        })
    }
}

/* pub const SERVER_CONFIG_FILE_NAME: &str = "pmj_server_config.json";

#[derive(Debug, serde::Deserialize, serde::Serialize)]
pub struct PMJServerConfig {
    pub gamemode: GameModes,
}

impl Default for PMJServerConfig {
    fn default() -> Self {
        Self {
            gamemode: GameModes::Base,
        }
    }
}

pub fn read_server_config() -> PMJServerConfig {
    if fs::exists(SERVER_CONFIG_FILE_NAME).unwrap_or(false) {
        let config_str = fs::read_to_string(SERVER_CONFIG_FILE_NAME).unwrap();
        serde_json::from_str(&config_str).unwrap()
    } else {
        let default_config = PMJServerConfig::default();
        fs::write(
            SERVER_CONFIG_FILE_NAME,
            serde_json::to_string_pretty(&default_config).unwrap(),
        )
        .ok();
        default_config
    }
} */

pub fn init_tracing_fmt(member_name: &str) -> tracing_appender::non_blocking::WorkerGuard {
    let log_dir_path = dirs::data_local_dir()
        .unwrap_or(env::current_dir().unwrap())
        .join("positive_mahjong")
        .join("logs")
        .join(member_name);
    if !fs::exists(&log_dir_path).unwrap_or(false) {
        fs::create_dir_all(&log_dir_path).ok();
    }
    let guard = positive_tool_rs::pt::init_tracing(log_dir_path, Some(member_name.into()));
    debug!("成功初始化日誌。");
    guard
}

#[derive(Debug)]
pub struct WebsocketConnection {
    ws: Arc<RwLock<tungstenite::WebSocket<std::net::TcpStream>>>,
    handle: thread::JoinHandle<()>,
    pub read_sender: crossbeam::channel::Sender<tungstenite::Message>,
    pub read_result_receiver: crossbeam::channel::Receiver<tungstenite::Message>,
    pub write_sender: crossbeam::channel::Sender<tungstenite::Message>,
    read_receiver: crossbeam::channel::Receiver<tungstenite::Message>,
    read_result_sender: crossbeam::channel::Sender<tungstenite::Message>,
    write_receiver: crossbeam::channel::Receiver<tungstenite::Message>,
}

impl WebsocketConnection {
    pub fn new(raw_ws:tungstenite::WebSocket<std::net::TcpStream> )->Self{
        let ws = Arc::new(RwLock::new(raw_ws));
        let (read_sender, read_receiver) = crossbeam::channel::bounded(150);
        let (write_sender, write_receiver) = crossbeam::channel::bounded(150);
        let (read_result_sender, read_result_receiver) = crossbeam::channel::bounded(150);
        let thread_ws: Arc<RwLock<tungstenite::WebSocket<std::net::TcpStream>>> = ws.clone();
        let thread_read_r: crossbeam::channel::Receiver<tungstenite::Message> = read_receiver.clone();
        let thread_read_result_s: crossbeam::channel::Sender<tungstenite::Message> = read_result_sender.clone();
        let thread_write_r: crossbeam::channel::Receiver<tungstenite::Message> = write_receiver.clone();
        let handle = Self::spawn_thread(thread_ws, thread_read_r, thread_read_result_s, thread_write_r);
        Self { ws, handle, read_receiver,read_result_receiver,read_result_sender,read_sender,write_receiver,write_sender }
    }
    fn spawn_thread(thread_ws: Arc<RwLock<tungstenite::WebSocket<std::net::TcpStream>>>,
        thread_read_r: crossbeam::channel::Receiver<tungstenite::Message>,
        thread_read_result_s: crossbeam::channel::Sender<tungstenite::Message>,
        thread_write_r: crossbeam::channel::Receiver<tungstenite::Message>,
    ) -> thread::JoinHandle<()>{
        thread::spawn(
            move||{
                match thread_ws.try_write(){Ok(mut guard)=>
                loop {
                    if !thread_write_r.is_empty() {
                        match thread_write_r.try_recv() {
                            Ok(message)=>{
                                debug!("guard.send: {:?}", guard.send(message));
                            }
                            Err(e)=> {error!("error: {}", e);}
                        }
                    }
                    if !thread_read_r.is_empty() {
                        match thread_read_r.try_recv() {
                            Ok(_)=>{match guard.read() {
                                Ok(message) => {debug!("thread_read_result_s.send: {:?}", thread_read_result_s.send(message));}
                                Err(e) => { error!("error: {}", e);}
                            } }
                            Err(e) => { error!("error: {}", e);}
                        }
                    }
                    thread::sleep(time::Duration::from_secs_f32(0.1));
            },Err(e) => { error!("error: {}", e);}
                }
            }
        )
    }
}
