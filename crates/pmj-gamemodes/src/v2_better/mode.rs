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

//! V2Better 伺服器

use std::{
    self,
    net::{self, TcpListener, TcpStream},
    sync::{self, Arc, RwLock},
    thread, time,
};

use crossbeam;
use rand::{self, prelude::SliceRandom, seq::IndexedRandom};
use rayon::iter::{IntoParallelRefIterator, ParallelIterator};
use tracing::{debug, error, info, trace, warn};
use tungstenite::{Message, WebSocket, accept_with_config};

use pmj_shared::shared::{self, WebsocketConnection};

use crate::v2_better::shared::{
    self as mode_shared, PMJCard, PMJCardFlowerType, PMJCardType, PMJCardWordsType, PMJPlayer,
    PlayerGameActions,
};

#[derive(Debug)]
pub struct MsgMgrThreadResult {
    pub is_error: bool,
}

#[derive(Debug, Clone)]
pub enum MsgMgrTask {
    Read(u8),
    Write(u8, String),
    Ping,
    AddPlayer(Vec<PMJPlayer>),
}

#[derive(Debug)]
pub enum MsgMgrTaskResult {
    Read(String),
    Write,
    Ping,
    AddPlayer,
}

#[derive(Debug)]
pub struct MessageMgr {
    process_thread: thread::JoinHandle<MsgMgrThreadResult>,
    pub players: Vec<PMJPlayer>,
    task_sender:
        crossbeam::channel::Sender<(MsgMgrTask, crossbeam::channel::Sender<MsgMgrTaskResult>)>,
    tasks: Vec<(
        u64,
        MsgMgrTask,
        crossbeam::channel::Receiver<MsgMgrTaskResult>,
    )>,
    last_task_id: u64,
}
impl MessageMgr {
    pub fn new(players: Vec<PMJPlayer>) -> Self {
        let (handle, task_sender) = Self::spawn_thread(players.clone());

        Self {
            process_thread: handle,
            players,
            task_sender,
            tasks: Vec::new(),
            last_task_id: 0,
        }
    }

    pub fn get_task_result(&mut self, task_id: &u64) -> MsgMgrTaskResult {
        let mut task_index = 0;
        loop {
            let (tid, _tmsg, tresult) = self.tasks.get(task_index).unwrap();
            if tid == task_id {
                return tresult.recv().unwrap();
            } else {
                task_index += 1;
            }
        }
    }

    fn task_new(&mut self, task: MsgMgrTask) -> u64 {
        if self.process_thread.is_finished() {
            // Process thread in error, TODO
            let (handle, task_sender) = MessageMgr::spawn_thread(self.players.clone());
            self.process_thread = handle;
            self.task_sender = task_sender;
        }
        let (r_send, r_resv) = crossbeam::channel::bounded(2);
        self.last_task_id += 1;
        self.tasks.push((self.last_task_id, task.clone(), r_resv));
        let sender = self.task_sender.clone();
        sender.send((task, r_send)).ok();
        drop(sender);
        self.last_task_id
    }

    pub fn is_task_finish(&mut self, task_id: &u64) -> bool {
        let mut task_index = 0;
        loop {
            let (tid, _tmsg, tresult) = self.tasks.get(task_index).unwrap();
            if tid == task_id {
                return !tresult.is_empty();
            } else {
                task_index += 1;
            }
        }
    }

    pub fn task_add_player(&mut self, players: Vec<PMJPlayer>) -> u64 {
        self.players = players.clone();
        self.task_new(MsgMgrTask::AddPlayer(players))
    }

    pub fn task_read(&mut self, pid: u8) -> u64 {
        self.task_new(MsgMgrTask::Read(pid))
    }

    pub fn task_ping(&mut self) -> u64 {
        self.task_new(MsgMgrTask::Ping)
    }

    fn spawn_thread(
        mut players: Vec<PMJPlayer>,
    ) -> (
        thread::JoinHandle<MsgMgrThreadResult>,
        crossbeam::channel::Sender<(MsgMgrTask, crossbeam::channel::Sender<MsgMgrTaskResult>)>,
    ) {
        let (task_sender, task_receiver) = crossbeam::channel::unbounded::<(
            MsgMgrTask,
            crossbeam::channel::Sender<MsgMgrTaskResult>,
        )>();
        let handle = thread::spawn(move || {
            loop {
                match task_receiver.recv() {
                    Ok((task, result_sender)) => match task {
                        MsgMgrTask::Write(task_player, task_content) => {
                            let mut index = 0;
                            loop {
                                let p = players.get(index).unwrap();
                                if p.player_id == task_player {
                                    loop {
                                        match p
                                            .player_ws
                                            .write_sender
                                            .send(tungstenite::Message::text(&task_content))
                                        {
                                            Ok(_) => {
                                                result_sender.send(MsgMgrTaskResult::Write).ok();
                                                return MsgMgrThreadResult { is_error: false };
                                            }
                                            Err(e) => {
                                                warn!("msgmgr: {}", e);
                                            }
                                        }
                                        thread::sleep(time::Duration::from_secs(1));
                                    }
                                } else {
                                    index += 1;
                                }
                            }
                        }
                        MsgMgrTask::AddPlayer(add_players) => {
                            players = add_players;
                        }
                        MsgMgrTask::Ping => {
                            players.par_iter().for_each(|p| {
                                /* TODO: error process*/
                                let _ = p
                                    .player_ws
                                    .write_sender
                                    .send(tungstenite::Message::Ping(tungstenite::Bytes::new()));
                            });
                        }
                        MsgMgrTask::Read(task_player) => {
                            let mut index = 0;
                            loop {
                                let p = players.get(index).unwrap();
                                if p.player_id == task_player {
                                    loop {
                                        match p.player_ws.read_sender.send(()) {
                                            Ok(_) => {
                                                match p.player_ws.read_result_receiver.recv() {
                                                    Ok(msg) => match msg {
                                                        tungstenite::Message::Text(text) => {
                                                            result_sender
                                                                .send(MsgMgrTaskResult::Read(
                                                                    text.to_string(),
                                                                ))
                                                                .ok();
                                                            return MsgMgrThreadResult {
                                                                is_error: false,
                                                            };
                                                        }
                                                        tungstenite::Message::Ping(_) => {}
                                                        tungstenite::Message::Pong(_) => {}
                                                        _ => {
                                                            warn!("unmatched message: {:?}", msg);
                                                        }
                                                    },
                                                    Err(e) => {
                                                        warn!("msgmgr: {}", e);
                                                    }
                                                }
                                            }
                                            Err(e) => {
                                                warn!("msgmgr: {}", e);
                                            }
                                        }
                                        thread::sleep(time::Duration::from_secs(1));
                                    }
                                } else {
                                    index += 1;
                                }
                            }
                        }
                    },
                    Err(_) => {
                        return MsgMgrThreadResult { is_error: true };
                    }
                }
            }
        });
        (handle, task_sender)
    }
}

fn write_reply(
    text: String,
    websocket: &mut WebSocket<TcpStream>,
) -> Result<(), tungstenite::error::Error> {
    trace!("enter_func {{ text: {} }}", text);
    debug!("準備回覆客戶端...");
    let reply: Message = Message::Text(text.into());
    let write_result = websocket.send(reply.clone());
    match write_result {
        Ok(_) => {
            info!("成功回覆客戶端。");
        }
        Err(ref e) => {
            warn!("write_reply: {}", e);
        }
    }
    write_result
}

// 處理單一客戶端連線的函式
fn handle_client(tcp_stream: TcpStream, backend: sync::Arc<sync::RwLock<PositiveMahjong>>) {
    tcp_stream
        .set_read_timeout(Some(time::Duration::from_secs(5)))
        .ok();
    tcp_stream
        .set_write_timeout(Some(time::Duration::from_secs(8)))
        .ok();
    tcp_stream.set_nodelay(true).ok();
    let client_ip = tcp_stream.peer_addr().unwrap().ip();
    info!("建立連線：{}", client_ip.to_string());
    let mut websocket: WebSocket<TcpStream> = match accept_with_config(
        tcp_stream,
        Some(tungstenite::protocol::WebSocketConfig::default()),
    ) {
        Ok(ws) => ws,
        Err(e) => {
            warn!("ws握手失敗：{}", e);
            return;
        }
    };

    info!("客戶端 Websocket 連線成功。");

    // 進入訊息接收迴圈
    'connection: loop {
        let message: tungstenite::Message;
        // 讀取訊息
        'read_msg: loop {
            match websocket.read() {
                Ok(msg) => {
                    message = msg;
                    break 'read_msg;
                }
                Err(e) => {
                    warn!("讀取錯誤：{}", e);
                    thread::sleep(std::time::Duration::from_secs_f32(1.5));
                }
            }
        }
        match message {
            Message::Text(text) => {
                trace!("message -> Message::Text => {}", text);
                let value = serde_json::from_str::<shared::ClientConnectRequestType>(&text);
                match value {
                    Ok(req) => {
                        if req.app_name != shared::PROJECT_NAME {
                            let _reply_result = write_reply(
                                "這是 `positive_mahjong` 的伺服器端！".to_string(),
                                &mut websocket,
                            );
                        } else {
                            let (result_player_id, wsender) = {
                                match backend.write() {
                                    Ok(mut guard) => guard.add_player(client_ip, websocket),
                                    Err(e) => {
                                        panic!("backend.write() Err: {}", e);
                                    }
                                }
                            };
                            let resp = match result_player_id {
                                Some(pid) => {
                                    debug!("後端已返回玩家識別碼：{}", pid.to_string());
                                    shared::ServerConnectResponceType {
                                        gamemode: shared::GameModes::V2Better,
                                        player_id: Some(pid),
                                        too_many_player: false,
                                    }
                                }
                                None => shared::ServerConnectResponceType {
                                    gamemode: shared::GameModes::V2Better,
                                    player_id: None,
                                    too_many_player: true,
                                },
                            };
                            let resp_msg = serde_json::to_string(&resp).unwrap();
                            let _ = wsender.send(tungstenite::Message::Text(resp_msg.into()));
                            info!("已回復客戶端初訊息。");
                            trace!("因為連接並回覆初訊息，將定期發送 Ping。");
                            loop {
                                let _ = wsender
                                    .send(tungstenite::Message::Ping(tungstenite::Bytes::new()));
                                thread::sleep(time::Duration::from_secs(3));
                            }
                        }
                    }
                    Err(e) => {
                        let msg = format!("客戶端請求格式（json）錯誤：{}", e);
                        debug!("{}", msg.clone());
                        let _reply_result = write_reply(msg, &mut websocket);
                    }
                }
            }
            Message::Binary(_data) => {
                // TODO: msgpack
                debug!("跳過Binary Message!");
            }
            Message::Ping(_) => {
                // 函式庫通常會自動處理 Pong，亦可手動處理
            }
            Message::Pong(_) => {
                // 忽略 Pong
            }
            Message::Close(_) => {
                info!("客戶端請求關閉連線");
                break 'connection;
            }
            Message::Frame(_) => {
                // 忽略原始帧
            }
        }
        thread::sleep(std::time::Duration::from_millis(1536)); //1.5sec
    }
}

pub fn main_v2_better(
    return_backend: bool,
    server_port: u16,
) -> Option<Arc<RwLock<PositiveMahjong>>> {
    let backend = sync::Arc::new(sync::RwLock::new(PositiveMahjong::new()));
    let server_addr_ipv4 = std::net::SocketAddr::V4(std::net::SocketAddrV4::new(
        std::net::Ipv4Addr::UNSPECIFIED,
        server_port,
    ));
    let server_addr_ipv6 = std::net::SocketAddr::V6(std::net::SocketAddrV6::new(
        std::net::Ipv6Addr::UNSPECIFIED,
        server_port,
        0,
        0,
    ));
    let mut servers = Vec::new();
    let server_backend_ipv4 = sync::Arc::clone(&backend);
    servers.push(thread::spawn(move || {
        handle_server(server_addr_ipv4, server_backend_ipv4)
    }));
    let server_backend_ipv6 = sync::Arc::clone(&backend);
    servers.push(thread::spawn(move || {
        handle_server(server_addr_ipv6, server_backend_ipv6)
    }));
    if return_backend {
        Some(backend)
    } else {
        info!("按 enter 開始遊戲");
        std::io::stdin().read_line(&mut String::new()).ok();
        loop {
            match backend.try_write() {
                Ok(mut guard) => {
                    guard.start_game();
                    break;
                }
                Err(e) => {
                    warn!("backend.try_write() => {:?}", e);
                    thread::sleep(time::Duration::from_millis(500));
                }
            }
        }
        'join_servers: loop {
            match servers.pop() {
                Some(server) => {
                    let thread_result = server.join();
                    debug!("thread_result: {:?}", thread_result);
                }
                None => {
                    break 'join_servers;
                }
            }
        }
        None
    }
}

fn handle_server(addr: net::SocketAddr, backend: sync::Arc<sync::RwLock<PositiveMahjong>>) {
    // 建立 TCP Listener
    let listener: TcpListener = match TcpListener::bind(addr) {
        Ok(i) => {
            info!("已綁定：{}", addr.clone());
            i
        }
        Err(e) => {
            warn!("無法綁定Port：{}", e);
            return;
        }
    };
    let mut thread_handles = Vec::new();
    for stream_result in listener.incoming() {
        match stream_result {
            Ok(stream) => {
                let thread_backend = sync::Arc::clone(&backend);
                let handle = std::thread::spawn(move || {
                    handle_client(stream, thread_backend);
                });
                thread_handles.push(handle);
            }
            Err(e) => {
                warn!("連線失敗：{}", e);
            }
        }
    }
    let sleep_dur = std::time::Duration::from_millis(700);
    for handle in thread_handles {
        if !handle.is_finished() {
            thread::sleep(sleep_dur);
        }
    }
}

#[derive(Debug)]
pub struct PositiveMahjong {
    players: Vec<PMJPlayer>,
    is_game_start: bool,
    is_game_finish: bool,
    /// 未被 使用/抽取 的牌
    unused_card: Vec<PMJCard>,
    msg_mgr: MessageMgr,
    room_msg_send_rx: crossbeam::channel::Receiver<mode_shared::ServerRoomMsg>,
    pub room_msg_send_tx: crossbeam::channel::Sender<mode_shared::ServerRoomMsg>,
    pub room_msg_read_rx: crossbeam::channel::Receiver<mode_shared::ServerRoomMsg>,
    room_msg_read_tx: crossbeam::channel::Sender<mode_shared::ServerRoomMsg>,
    room_msgs: sync::Arc<sync::RwLock<Vec<mode_shared::ServerRoomMsg>>>,
}

impl PositiveMahjong {
    pub fn new() -> Self {
        let (room_msg_read_tx, room_msg_read_rx) = crossbeam::channel::bounded(150);
        let (room_msg_send_tx, room_msg_send_rx) = crossbeam::channel::bounded(150);
        let mut unused_card: Vec<PMJCard> = Vec::with_capacity(
            const {
                9 * 4 * 3
                    + 8
                    + [
                        PMJCardWordsType::East,
                        PMJCardWordsType::GreenDragon,
                        PMJCardWordsType::North,
                        PMJCardWordsType::RedDragon,
                        PMJCardWordsType::South,
                        PMJCardWordsType::West,
                        PMJCardWordsType::WhiteDragon,
                    ]
                    .len()
                    + [
                        PMJCardWordsType::East,
                        PMJCardWordsType::GreenDragon,
                        PMJCardWordsType::North,
                        PMJCardWordsType::RedDragon,
                        PMJCardWordsType::South,
                        PMJCardWordsType::West,
                        PMJCardWordsType::WhiteDragon,
                    ]
                    .len()
                        * 4
            },
        );
        //初始化`筒`
        for card_id in 1..=4 {
            for card_number in 1..=9 {
                unused_card.push(PMJCard {
                    card_type: PMJCardType::Dots(card_number),
                    card_id,
                });
            }
        }
        //初始化`條`
        for card_id in 1..=4 {
            for card_number in 1..=9 {
                unused_card.push(PMJCard {
                    card_type: PMJCardType::Line(card_number),
                    card_id,
                });
            }
        }
        //初始化`萬`
        for card_id in 1..=4 {
            for card_number in 1..=9 {
                unused_card.push(PMJCard {
                    card_type: PMJCardType::TenThousand(card_number),
                    card_id,
                });
            }
        }
        //初始化`花`
        for flower_type in [
            PMJCardFlowerType::Bamboo,
            PMJCardFlowerType::Chrysanthemum,
            PMJCardFlowerType::Fall,
            PMJCardFlowerType::Orchid,
            PMJCardFlowerType::Plum,
            PMJCardFlowerType::Spring,
            PMJCardFlowerType::Summer,
            PMJCardFlowerType::Winter,
        ] {
            unused_card.push(PMJCard {
                card_type: PMJCardType::Flower(flower_type),
                card_id: 1,
            });
        }
        //初始化`字`
        for card_id in 1..=4 {
            for word_type in [
                PMJCardWordsType::East,
                PMJCardWordsType::GreenDragon,
                PMJCardWordsType::North,
                PMJCardWordsType::RedDragon,
                PMJCardWordsType::South,
                PMJCardWordsType::West,
                PMJCardWordsType::WhiteDragon,
            ] {
                unused_card.push(PMJCard {
                    card_type: PMJCardType::Words(word_type),
                    card_id,
                });
            }
        }
        //
        let instance = Self {
            players: Vec::new(),
            is_game_finish: false,
            is_game_start: false,
            unused_card,
            msg_mgr: MessageMgr::new(Vec::new()),
            room_msg_read_rx,
            room_msg_read_tx,
            room_msg_send_rx,
            room_msg_send_tx,
            room_msgs: sync::Arc::new(sync::RwLock::new(Vec::new())),
        };
        instance.room_msg_spawn();
        instance
    }

    fn room_msg_spawn(&self) {
        let thread_msgs = self.room_msgs.clone();
        let thread_send_rx = self.room_msg_send_rx.clone();
        let thread_read_tx = self.room_msg_read_tx.clone();
        thread::spawn(move || match thread_msgs.write() {
            Ok(mut guard) => loop {
                if !thread_send_rx.is_empty() {
                    match thread_send_rx.try_recv() {
                        Ok(room_msg) => {
                            guard.push(room_msg.clone());
                            debug!("thread_read_tx.send: {:?}", thread_read_tx.send(room_msg));
                        }
                        Err(e) => {
                            error!("error: {:?}", e);
                        }
                    }
                }
                thread::sleep(time::Duration::from_secs_f32(0.1));
            },
            Err(e) => {
                error!("error: {}", e);
            }
        });
    }
    /* pub fn say_root_msg(&self, msg: String) {
        let thread_rmsg = self.room_msgs.clone();
        let root_msg = mode_shared::ServerRoomMsg::RootSay(msg);
        loop {
            match thread_rmsg.try_write() {
                Ok(mut guard) => {
                    guard.push(root_msg.clone());
                    drop(guard);
                    break;
                }
                Err(e) => {
                    warn!("say_root_msg: {}", e);
                    thread::sleep(time::Duration::from_millis(700));
                }
            }
        }
        self.players.par_iter().for_each(|player| {
            let player_ws = player.player_ws.clone();
            let msg = serde_json::to_string(&mode_shared::ServerMessage::RoomMsg(root_msg.clone()))
                .unwrap();
            loop {
                match player_ws.write() {
                    Ok(mut guard) => {
                        match guard.send(tungstenite::Message::Text(msg.clone().into())) {
                            Ok(_) => {
                                break;
                            }
                            Err(e) => {
                                warn!("say_root_msg: {}", e);
                                thread::sleep(time::Duration::from_millis(700));
                            }
                        }
                    }
                    Err(e) => {
                        warn!("say_root_msg: {}", e);
                        thread::sleep(time::Duration::from_millis(700));
                    }
                }
            }
        });
    } */

    pub fn get_players_info(&self) -> Vec<PMJPlayer> {
        self.players.clone()
    }

    pub fn is_game_start(&self) -> bool {
        self.is_game_start
    }

    pub fn is_game_finish(&self) -> bool {
        self.is_game_finish
    }

    /// 返回 player_id 或是 None (人數已滿)
    ///
    /// TODO: 用 Result 替換 Option
    pub fn add_player(
        &mut self,
        player_ip_addr: net::IpAddr,
        player_ws: WebSocket<TcpStream>,
    ) -> (Option<u8>, crossbeam::channel::Sender<tungstenite::Message>) {
        let current_player_count = self.players.len();
        let wscon = WebsocketConnection::new(player_ws);
        let wsender = wscon.write_sender.clone();
        (
            if (current_player_count as u8) < mode_shared::MAX_PLAYER_COUNT {
                let player_id: u8 = (current_player_count + 1) as u8;
                self.players.push(PMJPlayer {
                    player_ip_addr,
                    player_id,
                    player_ws: wscon,
                    player_hand_cards: Vec::new(),
                    player_used_cards: Vec::new(),
                });
                self.msg_mgr.task_add_player(self.players.clone());
                Some(player_id)
            } else {
                None
            },
            wsender,
        )
    }

    /// 開始遊戲
    pub fn start_game(&mut self) {
        self.is_game_start = true;
        let game_start_msg = serde_json::to_string(&mode_shared::ServerMessage::GameMsg(
            mode_shared::ServerGameMsg::GameStart,
        ))
        .unwrap();
        self.players.par_iter().for_each(|player| {
            info!(
                "start_game -> 通知遊戲開始：{}. {}",
                player.player_id,
                player.player_ip_addr.to_string()
            );
            let _ = player
                .player_ws
                .write_sender
                .send(tungstenite::Message::Text(game_start_msg.clone().into()));
        });
        // rng init
        let mut rng = rand::rng();
        self.unused_card.shuffle(&mut rng);
        // 四次
        for _ in 0..4 {
            for player in self.players.iter_mut() {
                // 一次4張
                for _ in 0..4 {
                    let card = self.unused_card.choose(&mut rng).unwrap();
                    let mut index = 0;
                    'find_index: for i in self.unused_card.iter() {
                        if i == card {
                            break 'find_index;
                        } else {
                            index += 1;
                        }
                    }
                    let player_card = self.unused_card.remove(index);
                    player.player_hand_cards.push(player_card);
                }
            }
        }
        // 通知手牌變動
        self.players.par_iter().for_each(|player| {
            info!(
                "start_game -> 通知手牌變動： {}. {}, 卡牌：{:?}",
                player.player_id,
                player.player_ip_addr.to_string(),
                player.player_hand_cards.clone()
            );
            let hand_card_msg = serde_json::to_string(&mode_shared::ServerMessage::GameMsg(
                mode_shared::ServerGameMsg::HandCardChange(player.player_hand_cards.clone()),
            ))
            .unwrap();
            let _ = player
                .player_ws
                .write_sender
                .send(tungstenite::Message::text(hand_card_msg));
        });
        self.game_loop();
    }

    /// 遊戲旋環
    fn game_loop(&mut self) {
        let mut current_turn_player_id: u8 = 1;
        let mut current_action: PlayerGameActions;
        let mut last_turn_player_id: u8 = 0;
        let mut last_action = mode_shared::PlayerGameActions::GetCard;
        let mut last_action_need_throw: bool = false;
        let mut threw_card: Option<PMJCard> = None;
        let players_count = self.players.len() as u8;
        // rng init
        let mut rng = rand::rng();
        self.unused_card.shuffle(&mut rng);
        // main loop
        'game: loop {
            {
                let msg = serde_json::to_string(&mode_shared::ServerMessage::GameMsg(
                    mode_shared::ServerGameMsg::ChangedTurn(current_turn_player_id),
                ))
                .unwrap();
                self.players.par_iter().for_each(|player| {
                    let _ = player
                        .player_ws
                        .write_sender
                        .send(tungstenite::Message::Text(msg.clone().into()));
                });
            }
            {
                if last_action_need_throw {
                    let task_id = self.msg_mgr.task_read(last_turn_player_id);
                    'wait_task: loop {
                        if self.msg_mgr.is_task_finish(&task_id) {
                            let tresult = match self.msg_mgr.get_task_result(&task_id) {
                                MsgMgrTaskResult::Read(tresult) => tresult,
                                _ => {
                                    panic!("wrong task result!")
                                }
                            };
                            let msg = serde_json::from_str::<mode_shared::ClientMessage>(&tresult)
                                .unwrap();
                            match msg {
                                mode_shared::ClientMessage::GameMsg(cgm) => match cgm {
                                    mode_shared::ClientGameMsg::Pga(pga) => match pga {
                                        PlayerGameActions::ThrowCard(card) => {
                                            current_action = PlayerGameActions::ThrowCard(card);
                                            current_turn_player_id = last_turn_player_id;
                                            break 'wait_task;
                                        }
                                        _ => {
                                            warn!("玩家錯誤行為！");
                                        }
                                    },
                                },
                                mode_shared::ClientMessage::RoomMsg(_crm) => {
                                    todo!("not support yet!");
                                }
                            }
                        } else {
                            thread::sleep(time::Duration::from_secs(1));
                        }
                    }
                } else {
                    'wait_action: loop {
                        self.players.iter().for_each(|p| {
                            let _ = p.player_ws.read_sender.send(());
                        });
                        loop {
                            for p in self.players.iter() {
                                if !p.player_ws.read_result_receiver.is_empty() {
                                    if let Message::Text(text) =
                                        p.player_ws.read_result_receiver.recv().unwrap()
                                    {
                                        let msg =
                                            serde_json::from_str::<mode_shared::ClientMessage>(
                                                &text,
                                            )
                                            .unwrap();
                                        match msg {
                                            mode_shared::ClientMessage::GameMsg(cgm) => {
                                                match cgm {
                                                    mode_shared::ClientGameMsg::Pga(pga) => {
                                                        // 此區域只做簡易檢查
                                                        // 詳細檢查交給後面
                                                        match pga {
                                                            PlayerGameActions::ReplaceFlower(_) => {
                                                                if p.player_id
                                                                    == current_turn_player_id
                                                                {
                                                                    current_action = pga;
                                                                    break 'wait_action;
                                                                } else {
                                                                    // 客戶端錯誤訊息
                                                                    //todo!("not impl yet!");
                                                                    warn!("客戶端錯誤訊息");
                                                                }
                                                            }
                                                            PlayerGameActions::Triplet {
                                                                with: _,
                                                                triplet_card: _,
                                                            } => {
                                                                current_action = pga;
                                                                current_turn_player_id =
                                                                    p.player_id;
                                                                break 'wait_action;
                                                            }
                                                            PlayerGameActions::Eat {
                                                                with: _,
                                                                eat_card: _,
                                                            } => {
                                                                if p.player_id
                                                                    == current_turn_player_id
                                                                    && threw_card.is_some()
                                                                {
                                                                    current_action = pga;
                                                                    break 'wait_action;
                                                                } else {
                                                                    // 客戶端錯誤訊息
                                                                    //todo!("not impl yet!");
                                                                    warn!("客戶端錯誤訊息");
                                                                }
                                                            }
                                                            PlayerGameActions::GetCard => {
                                                                if p.player_id
                                                                    == current_turn_player_id
                                                                {
                                                                    current_action = pga;
                                                                    break 'wait_action;
                                                                } else {
                                                                    // 客戶端錯誤訊息
                                                                    //todo!("not impl yet!");
                                                                    warn!("客戶端錯誤訊息");
                                                                }
                                                            }
                                                            PlayerGameActions::ThrowCard(_card) => {
                                                                error!("??????：應在上個if處理");
                                                                panic!("這很奇怪");
                                                            }
                                                            PlayerGameActions::ExposedKong {
                                                                with: _,
                                                                kong_card: _,
                                                            } => {
                                                                if last_turn_player_id
                                                                    == p.player_id
                                                                    && last_action.is_throw_card()
                                                                {
                                                                    warn!("不允許的行為！");
                                                                } else {
                                                                    current_turn_player_id =
                                                                        p.player_id;
                                                                    current_action = pga;
                                                                    break 'wait_action;
                                                                }
                                                            }
                                                            PlayerGameActions::ConcealedKong {
                                                                with: _,
                                                                kong_card: _,
                                                            } => {
                                                                if last_turn_player_id
                                                                    == p.player_id
                                                                    && last_action.is_get_card()
                                                                {
                                                                    current_turn_player_id =
                                                                        p.player_id;
                                                                    current_action = pga;
                                                                    break 'wait_action;
                                                                } else {
                                                                    warn!("不允許的行為！");
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                            mode_shared::ClientMessage::RoomMsg(crm) => {
                                                // TODO: catch at msgmgr
                                                let _ = self.room_msg_send_tx.send(
                                                    mode_shared::ServerRoomMsg::PlayerSay(
                                                        p.player_id,
                                                        crm,
                                                    ),
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            {
                let msg = serde_json::to_string(&mode_shared::ServerMessage::GameMsg(
                    mode_shared::ServerGameMsg::PlayerAction(
                        current_turn_player_id,
                        current_action.clone(),
                    ),
                ))
                .unwrap();
                self.players.par_iter().for_each(|player| {
                    let _ = player
                        .player_ws
                        .write_sender
                        .send(tungstenite::Message::Text(msg.clone().into()));
                });
            }
            match current_action {
                PlayerGameActions::ExposedKong {
                    with: (ref with1, ref with2, ref with3),
                    ref kong_card,
                } => {
                    for card in [with1.clone(), with2.clone(), with3.clone()] {
                        let p = self
                            .players
                            .get((current_turn_player_id - 1) as usize)
                            .unwrap();
                        if !p.player_hand_cards.contains(&card) {
                            warn!(
                                "玩家({})無此牌: {}",
                                current_turn_player_id.clone(),
                                card.clone()
                            );
                            current_turn_player_id = last_turn_player_id + 1;
                            continue 'game;
                        } else if card.card_type != kong_card.card_type {
                            warn!("玩家 ExposedKong 的卡牌類型不相同！");
                            current_turn_player_id = last_turn_player_id + 1;
                            continue 'game;
                        } else if card.card_type.is_flower() || card.card_type.is_words() {
                            warn!("花字不可杠！");
                            current_turn_player_id = last_turn_player_id + 1;
                            continue 'game;
                        }
                    }
                    let with1_card_num = match with1.card_type {
                        mode_shared::PMJCardType::Dots(num) => num,
                        mode_shared::PMJCardType::Line(num) => num,
                        mode_shared::PMJCardType::TenThousand(num) => num,
                        mode_shared::PMJCardType::Flower(ref _flower_type) => {
                            panic!("????: 上個 if 應該處理！");
                        }
                        mode_shared::PMJCardType::Words(ref word_type) => match word_type {
                            mode_shared::PMJCardWordsType::East => 1,
                            mode_shared::PMJCardWordsType::GreenDragon => 2,
                            mode_shared::PMJCardWordsType::North => 3,
                            mode_shared::PMJCardWordsType::RedDragon => 4,
                            mode_shared::PMJCardWordsType::South => 5,
                            mode_shared::PMJCardWordsType::West => 6,
                            mode_shared::PMJCardWordsType::WhiteDragon => 7,
                        },
                    };
                    let with2_card_num = match with2.card_type {
                        mode_shared::PMJCardType::Dots(num) => num,
                        mode_shared::PMJCardType::Line(num) => num,
                        mode_shared::PMJCardType::TenThousand(num) => num,
                        mode_shared::PMJCardType::Flower(ref _flower_type) => {
                            panic!("????: 上個 if 應該處理！");
                        }
                        mode_shared::PMJCardType::Words(ref word_type) => match word_type {
                            mode_shared::PMJCardWordsType::East => 1,
                            mode_shared::PMJCardWordsType::GreenDragon => 2,
                            mode_shared::PMJCardWordsType::North => 3,
                            mode_shared::PMJCardWordsType::RedDragon => 4,
                            mode_shared::PMJCardWordsType::South => 5,
                            mode_shared::PMJCardWordsType::West => 6,
                            mode_shared::PMJCardWordsType::WhiteDragon => 7,
                        },
                    };
                    let with3_card_num = match with3.card_type {
                        mode_shared::PMJCardType::Dots(num) => num,
                        mode_shared::PMJCardType::Line(num) => num,
                        mode_shared::PMJCardType::TenThousand(num) => num,
                        mode_shared::PMJCardType::Flower(ref _flower_type) => {
                            panic!("????: 上個 if 應該處理！");
                        }
                        mode_shared::PMJCardType::Words(ref word_type) => match word_type {
                            mode_shared::PMJCardWordsType::East => 1,
                            mode_shared::PMJCardWordsType::GreenDragon => 2,
                            mode_shared::PMJCardWordsType::North => 3,
                            mode_shared::PMJCardWordsType::RedDragon => 4,
                            mode_shared::PMJCardWordsType::South => 5,
                            mode_shared::PMJCardWordsType::West => 6,
                            mode_shared::PMJCardWordsType::WhiteDragon => 7,
                        },
                    };
                    let kong_card_num = match kong_card.card_type {
                        mode_shared::PMJCardType::Dots(num) => num,
                        mode_shared::PMJCardType::Line(num) => num,
                        mode_shared::PMJCardType::TenThousand(num) => num,
                        mode_shared::PMJCardType::Flower(ref _flower_type) => {
                            panic!("????: 上個 if 應該處理！");
                        }
                        mode_shared::PMJCardType::Words(ref word_type) => match word_type {
                            mode_shared::PMJCardWordsType::East => 1,
                            mode_shared::PMJCardWordsType::GreenDragon => 2,
                            mode_shared::PMJCardWordsType::North => 3,
                            mode_shared::PMJCardWordsType::RedDragon => 4,
                            mode_shared::PMJCardWordsType::South => 5,
                            mode_shared::PMJCardWordsType::West => 6,
                            mode_shared::PMJCardWordsType::WhiteDragon => 7,
                        },
                    };
                    if with1_card_num == with2_card_num
                        && with2_card_num == with3_card_num
                        && with3_card_num == kong_card_num
                    {
                        last_action_need_throw = false;
                        let player = self
                            .players
                            .get_mut(current_turn_player_id as usize)
                            .unwrap();
                        player.player_used_cards.push((
                            vec![
                                with1.clone(),
                                with2.clone(),
                                with3.clone(),
                                kong_card.clone(),
                            ],
                            mode_shared::GameActions::ExposedKong,
                        ));
                        for card in [with1.clone(), with2.clone(), with3.clone()] {
                            let mut cindex = 0;
                            loop {
                                let c = player.player_hand_cards.get(cindex).unwrap();
                                if c == &card {
                                    break;
                                } else {
                                    cindex += 1;
                                }
                            }
                            player.player_hand_cards.remove(cindex);
                        }
                        {
                            let got_card = self.unused_card.choose(&mut rng).unwrap();

                            let mut index = 0;
                            'find_index: for i in self.unused_card.iter() {
                                if i == got_card {
                                    break 'find_index;
                                } else {
                                    index += 1;
                                }
                            }
                            let player_card = self.unused_card.remove(index);
                            player.player_hand_cards.push(player_card.clone());
                        }
                        {
                            {
                                let msg =
                                    serde_json::to_string(&mode_shared::ServerMessage::GameMsg(
                                        mode_shared::ServerGameMsg::HandCardChange(
                                            player.player_hand_cards.clone(),
                                        ),
                                    ))
                                    .unwrap();
                                let _ = player
                                    .player_ws
                                    .write_sender
                                    .send(tungstenite::Message::Text(msg.into()));
                            }
                            {
                                let msg =
                                    serde_json::to_string(&mode_shared::ServerMessage::GameMsg(
                                        mode_shared::ServerGameMsg::PlayerAction(
                                            player.player_id,
                                            PlayerGameActions::ExposedKong {
                                                with: (with1.clone(), with2.clone(), with3.clone()),
                                                kong_card: kong_card.clone(),
                                            },
                                        ),
                                    ))
                                    .unwrap();
                                self.players.par_iter().for_each(|p| {
                                    let _ = p
                                        .player_ws
                                        .write_sender
                                        .send(tungstenite::Message::Text(msg.clone().into()));
                                });
                            }
                        }
                    }
                }
                PlayerGameActions::ReplaceFlower(ref flower_card) => {
                    for card in [flower_card.clone()] {
                        let p = self
                            .players
                            .get((current_turn_player_id - 1) as usize)
                            .unwrap();
                        if !p.player_hand_cards.contains(&card) {
                            warn!(
                                "玩家({})無此牌: {}",
                                current_turn_player_id.clone(),
                                card.clone()
                            );
                            current_turn_player_id = last_turn_player_id + 1;
                            continue 'game;
                        } else if !card.card_type.is_flower() {
                            warn!("玩家 Triplet 的卡牌類型不相同！");
                            current_turn_player_id = last_turn_player_id + 1;
                            continue 'game;
                        }
                    }
                    let player = self
                        .players
                        .get_mut(current_turn_player_id as usize)
                        .unwrap();
                    for card in [flower_card.clone()] {
                        let mut cindex = 0;
                        loop {
                            let c = player.player_hand_cards.get(cindex).unwrap();
                            if c == &card {
                                break;
                            } else {
                                cindex += 1;
                            }
                        }
                        player.player_hand_cards.remove(cindex);
                    }
                    'choose_card: loop {
                        let got_card = self.unused_card.choose(&mut rng).unwrap();
                        if !got_card.card_type.is_flower() {
                            let mut index = 0;
                            'find_index: for i in self.unused_card.iter() {
                                if i == got_card {
                                    break 'find_index;
                                } else {
                                    index += 1;
                                }
                            }
                            let player_card = self.unused_card.remove(index);
                            player.player_hand_cards.push(player_card.clone());
                            let client_msg =
                                serde_json::to_string(&mode_shared::ServerMessage::GameMsg(
                                    mode_shared::ServerGameMsg::HandCardChange(
                                        player.player_hand_cards.clone(),
                                    ),
                                ))
                                .unwrap();
                            let _ = player
                                .player_ws
                                .write_sender
                                .send(tungstenite::Message::Text(client_msg.into()));
                            break 'choose_card;
                        }
                    }

                    last_action_need_throw = true;
                    threw_card = None;
                }
                PlayerGameActions::Triplet {
                    with: (ref with1, ref with2),
                    ref triplet_card,
                } => {
                    for card in [with1.clone(), with2.clone()] {
                        let p = self
                            .players
                            .get((current_turn_player_id - 1) as usize)
                            .unwrap();
                        if !p.player_hand_cards.contains(&card) {
                            warn!(
                                "玩家({})無此牌: {}",
                                current_turn_player_id.clone(),
                                card.clone()
                            );
                            current_turn_player_id = last_turn_player_id + 1;
                            continue 'game;
                        } else if card.card_type != triplet_card.card_type {
                            warn!("玩家 Triplet 的卡牌類型不相同！");
                            current_turn_player_id = last_turn_player_id + 1;
                            continue 'game;
                        } else if card.card_type.is_flower() || card.card_type.is_words() {
                            warn!("花字不可碰！");
                            current_turn_player_id = last_turn_player_id + 1;
                            continue 'game;
                        }
                    }
                    let with1_card_num = match with1.card_type {
                        mode_shared::PMJCardType::Dots(num) => num,
                        mode_shared::PMJCardType::Line(num) => num,
                        mode_shared::PMJCardType::TenThousand(num) => num,
                        mode_shared::PMJCardType::Flower(ref _flower_type) => {
                            panic!("????: 上個 if 應該處理！");
                        }
                        mode_shared::PMJCardType::Words(ref word_type) => match word_type {
                            mode_shared::PMJCardWordsType::East => 1,
                            mode_shared::PMJCardWordsType::GreenDragon => 2,
                            mode_shared::PMJCardWordsType::North => 3,
                            mode_shared::PMJCardWordsType::RedDragon => 4,
                            mode_shared::PMJCardWordsType::South => 5,
                            mode_shared::PMJCardWordsType::West => 6,
                            mode_shared::PMJCardWordsType::WhiteDragon => 7,
                        },
                    };
                    let with2_card_num = match with2.card_type {
                        mode_shared::PMJCardType::Dots(num) => num,
                        mode_shared::PMJCardType::Line(num) => num,
                        mode_shared::PMJCardType::TenThousand(num) => num,
                        mode_shared::PMJCardType::Flower(ref _flower_type) => {
                            panic!("????: 上個 if 應該處理！");
                        }
                        mode_shared::PMJCardType::Words(ref word_type) => match word_type {
                            mode_shared::PMJCardWordsType::East => 1,
                            mode_shared::PMJCardWordsType::GreenDragon => 2,
                            mode_shared::PMJCardWordsType::North => 3,
                            mode_shared::PMJCardWordsType::RedDragon => 4,
                            mode_shared::PMJCardWordsType::South => 5,
                            mode_shared::PMJCardWordsType::West => 6,
                            mode_shared::PMJCardWordsType::WhiteDragon => 7,
                        },
                    };
                    let triplet_card_num = match triplet_card.card_type {
                        mode_shared::PMJCardType::Dots(num) => num,
                        mode_shared::PMJCardType::Line(num) => num,
                        mode_shared::PMJCardType::TenThousand(num) => num,
                        mode_shared::PMJCardType::Flower(ref _flower_type) => {
                            panic!("????: 上個 if 應該處理！");
                        }
                        mode_shared::PMJCardType::Words(ref word_type) => match word_type {
                            mode_shared::PMJCardWordsType::East => 1,
                            mode_shared::PMJCardWordsType::GreenDragon => 2,
                            mode_shared::PMJCardWordsType::North => 3,
                            mode_shared::PMJCardWordsType::RedDragon => 4,
                            mode_shared::PMJCardWordsType::South => 5,
                            mode_shared::PMJCardWordsType::West => 6,
                            mode_shared::PMJCardWordsType::WhiteDragon => 7,
                        },
                    };
                    if with1_card_num == with2_card_num && with2_card_num == triplet_card_num {
                        last_action_need_throw = true;
                        let player = self
                            .players
                            .get_mut(current_turn_player_id as usize)
                            .unwrap();
                        player.player_used_cards.push((
                            vec![with1.clone(), with2.clone(), triplet_card.clone()],
                            mode_shared::GameActions::Triplet,
                        ));
                        for card in [with1.clone(), with2.clone()] {
                            let mut cindex = 0;
                            loop {
                                let c = player.player_hand_cards.get(cindex).unwrap();
                                if c == &card {
                                    break;
                                } else {
                                    cindex += 1;
                                }
                            }
                            player.player_hand_cards.remove(cindex);
                        }
                        {
                            {
                                let msg =
                                    serde_json::to_string(&mode_shared::ServerMessage::GameMsg(
                                        mode_shared::ServerGameMsg::HandCardChange(
                                            player.player_hand_cards.clone(),
                                        ),
                                    ))
                                    .unwrap();
                                let _ = player
                                    .player_ws
                                    .write_sender
                                    .send(tungstenite::Message::Text(msg.clone().into()));
                            }
                            {
                                let msg =
                                    serde_json::to_string(&mode_shared::ServerMessage::GameMsg(
                                        mode_shared::ServerGameMsg::PlayerAction(
                                            player.player_id,
                                            PlayerGameActions::Triplet {
                                                with: (with1.clone(), with2.clone()),
                                                triplet_card: triplet_card.clone(),
                                            },
                                        ),
                                    ))
                                    .unwrap();
                                self.players.par_iter().for_each(|p| {
                                    let _ = p
                                        .player_ws
                                        .write_sender
                                        .send(tungstenite::Message::Text(msg.clone().into()));
                                });
                            }
                        }
                    }
                }
                PlayerGameActions::Eat {
                    with: (ref with1, ref with2),
                    ref eat_card,
                } => {
                    for card in [with1.clone(), with2.clone()] {
                        let p = self
                            .players
                            .get((current_turn_player_id - 1) as usize)
                            .unwrap();
                        if !p.player_hand_cards.contains(&card) {
                            warn!(
                                "玩家({})無此牌: {}",
                                current_turn_player_id.clone(),
                                card.clone()
                            );
                            current_turn_player_id = last_turn_player_id + 1;
                            continue 'game;
                        } else if card.card_type != eat_card.card_type {
                            warn!("玩家 Eat 的卡牌類型不相同！");
                            current_turn_player_id = last_turn_player_id + 1;
                            continue 'game;
                        } else if card.card_type.is_flower() || card.card_type.is_words() {
                            warn!("花字不可吃！");
                            current_turn_player_id = last_turn_player_id + 1;
                            continue 'game;
                        }
                    }
                    let mut card_nums = Vec::new();
                    for card in [with1.clone(), with2.clone(), eat_card.clone()] {
                        match card.card_type {
                            PMJCardType::Flower(_) | PMJCardType::Words(_) => {
                                error!("?????: 上個if 就該解決");
                                panic!("?????: 上個if 就該解決");
                            }
                            PMJCardType::Dots(num)
                            | PMJCardType::Line(num)
                            | PMJCardType::TenThousand(num) => {
                                card_nums.push(num);
                            }
                        }
                    }
                    card_nums.sort();
                    if !((card_nums.get(1).unwrap() == &(card_nums.first().unwrap() + 1))
                        && (card_nums.get(2).unwrap() == &(card_nums.get(1).unwrap() + 1)))
                    {
                        warn!("EAT：卡牌數字非連續！");
                        current_turn_player_id = last_turn_player_id + 1;
                        continue 'game;
                    } else {
                        last_action_need_throw = true;
                        let player = self
                            .players
                            .get_mut(current_turn_player_id as usize)
                            .unwrap();
                        player.player_used_cards.push((
                            vec![with1.clone(), with2.clone(), eat_card.clone()],
                            mode_shared::GameActions::Eat,
                        ));
                        for card in [with1.clone(), with2.clone()] {
                            let mut cindex = 0;
                            loop {
                                let c = player.player_hand_cards.get(cindex).unwrap();
                                if c == &card {
                                    break;
                                } else {
                                    cindex += 1;
                                }
                            }
                            player.player_hand_cards.remove(cindex);
                        }
                        {
                            {
                                let msg =
                                    serde_json::to_string(&mode_shared::ServerMessage::GameMsg(
                                        mode_shared::ServerGameMsg::HandCardChange(
                                            player.player_hand_cards.clone(),
                                        ),
                                    ))
                                    .unwrap();
                                let _ = player
                                    .player_ws
                                    .write_sender
                                    .send(tungstenite::Message::Text(msg.into()));
                            }
                            {
                                let msg =
                                    serde_json::to_string(&mode_shared::ServerMessage::GameMsg(
                                        mode_shared::ServerGameMsg::PlayerAction(
                                            player.player_id,
                                            PlayerGameActions::Eat {
                                                with: (with1.clone(), with2.clone()),
                                                eat_card: eat_card.clone(),
                                            },
                                        ),
                                    ))
                                    .unwrap();
                                self.players.par_iter().for_each(|p| {
                                    let _ = p
                                        .player_ws
                                        .write_sender
                                        .send(tungstenite::Message::Text(msg.clone().into()));
                                });
                            }
                        }
                    }
                }
                PlayerGameActions::GetCard => {
                    let player = self
                        .players
                        .get_mut((current_turn_player_id - 1) as usize) // `-1` to match index
                        .unwrap();
                    {
                        'choose_card: loop {
                            let got_card = self.unused_card.choose(&mut rng).unwrap();
                            if !got_card.card_type.is_flower() {
                                let mut index = 0;
                                'find_index: for i in self.unused_card.iter() {
                                    if i == got_card {
                                        break 'find_index;
                                    } else {
                                        index += 1;
                                    }
                                }
                                let player_card = self.unused_card.remove(index);
                                player.player_hand_cards.push(player_card.clone());
                                let client_msg =
                                    serde_json::to_string(&mode_shared::ServerMessage::GameMsg(
                                        mode_shared::ServerGameMsg::GetCard(player_card),
                                    ))
                                    .unwrap();
                                let _ = player
                                    .player_ws
                                    .write_sender
                                    .send(tungstenite::Message::Text(client_msg.into()));
                                break 'choose_card;
                            }
                        }
                    }
                    last_action_need_throw = true;
                    threw_card = None;
                }
                PlayerGameActions::ThrowCard(ref want_throw_card_ref) => {
                    let want_throw_card = want_throw_card_ref.clone();
                    let player = self
                        .players
                        .get_mut((current_turn_player_id - 1) as usize)
                        .unwrap();
                    if player.player_hand_cards.contains(&want_throw_card) {
                        let mut card_index: usize = 0;
                        'find_index: loop {
                            if &want_throw_card == player.player_hand_cards.get(card_index).unwrap()
                            {
                                break 'find_index;
                            } else {
                                card_index += 1;
                            }
                        }
                        threw_card = Some(player.player_hand_cards.remove(card_index));
                        let client_msg =
                            serde_json::to_string(&mode_shared::ServerMessage::GameMsg(
                                mode_shared::ServerGameMsg::HandCardChange(
                                    player.player_hand_cards.clone(),
                                ),
                            ))
                            .unwrap();
                        let _ = player
                            .player_ws
                            .write_sender
                            .send(tungstenite::Message::Text(client_msg.into()));
                        let msg_to_else_player =
                            serde_json::to_string(&mode_shared::ServerMessage::GameMsg(
                                mode_shared::ServerGameMsg::PlayerAction(
                                    current_turn_player_id,
                                    mode_shared::PlayerGameActions::ThrowCard(
                                        want_throw_card.clone(),
                                    ),
                                ),
                            ))
                            .unwrap();
                        self.players.par_iter().for_each(|p| {
                            let _ = p.player_ws.write_sender.send(tungstenite::Message::Text(
                                msg_to_else_player.clone().into(),
                            ));
                        });
                        last_action_need_throw = false;
                    } else {
                        warn!("玩家無此卡牌！");
                        continue 'game;
                    }
                }
                _ => {
                    error!("Not impl Yet! 不支援的動作！Action：{:?}", current_action);
                    panic!("not impl yet!");
                }
            }
            last_turn_player_id = current_turn_player_id;
            last_action = current_action.clone();
            if current_turn_player_id >= players_count {
                current_turn_player_id = 1;
            } else {
                current_turn_player_id += 1;
            }
        }
    }
}

impl Default for PositiveMahjong {
    fn default() -> Self {
        Self::new()
    }
}
