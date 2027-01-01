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

//! pmj_client_core::client

use std::{fmt::Display, net, thread, time};

use serde_json;
use tracing::{debug, error, info, trace, warn};
use tungstenite;
use url;

use pmj_gamemodes::{self, v2_better};
use pmj_shared::{self, shared::WebsocketConnection};

use crate::error;

#[derive(Debug)]
struct ClientTask {
    kind: CTaskKinds,
    handle: thread::JoinHandle<Result<Option<CTaskResult>, error::CCError>>,
}
#[derive(Debug, Clone)]
enum CTaskKinds {
    SendFirstMsgReq,
    ReadFirstMsgResp,
    PingPong,
    ReadWsMsg,
    DoPlayerGameAction(CCorePlayerGameActions),
}

#[derive(Debug, Clone)]
enum CTaskResult {
    ReadFirstmsgResp {
        player_id: u8,
        gamemode: pmj_shared::shared::GameModes,
    },
    ReadWebsocketMsgV2Better(pmj_gamemodes::v2_better::shared::ServerMessage),
}

#[derive(Debug, Clone)]
pub enum GMState {
    HomePage,
    V2Better(V2BetterState),
}

#[derive(Debug)]
pub struct ClientCore {
    ws: WebsocketConnection,
    tasks: Vec<ClientTask>,
    gamemode_state: GMState,
}

#[derive(Debug, Clone)]
pub struct V2BetterState {
    pub player_id: u8,
    pub cards: Vec<CCoreCard>,
    pub player_turn: Option<u8>,
    pub game_events: Vec<(u64, CCoreGameEvents)>,
    pub room_msgs: Vec<(u64, pmj_gamemodes::v2_better::shared::ServerRoomMsg)>,
}

#[derive(Debug, Clone)]
pub enum CCoreGameEvents {
    GameStart,GameFinish,
    ChangeTurn(u8),
    PlayerAction(u8, CCorePlayerGameActions),
    GetCard(CCoreCard),
    HandCardChange(Vec<CCoreCard>)
}

#[derive(Debug, Clone)]
pub enum CCoreCardType {
    ///萬
    TenThousand(u8),
    ///條
    Line(u8),
    ///筒
    Dots(u8),
    ///花
    Flower(CCoreCardFlowerType),
    ///字
    Words(CCoreCardWordsType),
}

#[derive(Debug, Clone)]
pub enum CCoreCardFlowerType {
    ///春
    Spring,
    ///夏
    Summer,
    ///秋
    Fall,
    ///冬
    Winter,
    ///梅
    Plum,
    ///蘭
    Orchid,
    ///竹
    Bamboo,
    ///菊
    Chrysanthemum,
}

#[derive(Debug, Clone)]
pub enum CCoreCardWordsType {
    ///東
    East,
    ///南
    South,
    ///西
    West,
    ///北
    North,
    ///紅中
    RedDragon,
    ///青發
    GreenDragon,
    ///白板
    WhiteDragon,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum CCoreCard {
    V2Better(v2_better::shared::PMJCard),
}

impl CCoreCard {
    pub fn card_id(&self) -> u8 {
        match self {
            Self::V2Better(card) => card.card_id,
        }
    }
    pub fn card_type(&self) -> CCoreCardType {
        match self {
            Self::V2Better(card) => match &card.card_type {
                v2_better::shared::PMJCardType::Dots(num) => CCoreCardType::Dots(*num),
                v2_better::shared::PMJCardType::Flower(flower) => {
                    CCoreCardType::Flower(match flower {
                        v2_better::shared::PMJCardFlowerType::Bamboo => CCoreCardFlowerType::Bamboo,
                        v2_better::shared::PMJCardFlowerType::Chrysanthemum => {
                            CCoreCardFlowerType::Chrysanthemum
                        }
                        v2_better::shared::PMJCardFlowerType::Fall => CCoreCardFlowerType::Fall,
                        v2_better::shared::PMJCardFlowerType::Orchid => CCoreCardFlowerType::Orchid,
                        v2_better::shared::PMJCardFlowerType::Plum => CCoreCardFlowerType::Plum,
                        v2_better::shared::PMJCardFlowerType::Spring => CCoreCardFlowerType::Spring,
                        v2_better::shared::PMJCardFlowerType::Summer => CCoreCardFlowerType::Summer,
                        v2_better::shared::PMJCardFlowerType::Winter => CCoreCardFlowerType::Winter,
                    })
                }
                v2_better::shared::PMJCardType::Line(num) => CCoreCardType::Line(*num),
                v2_better::shared::PMJCardType::TenThousand(num) => {
                    CCoreCardType::TenThousand(*num)
                }
                v2_better::shared::PMJCardType::Words(word) => CCoreCardType::Words(match word {
                    v2_better::shared::PMJCardWordsType::East => CCoreCardWordsType::East,
                    v2_better::shared::PMJCardWordsType::GreenDragon => {
                        CCoreCardWordsType::GreenDragon
                    }
                    v2_better::shared::PMJCardWordsType::North => CCoreCardWordsType::North,
                    v2_better::shared::PMJCardWordsType::RedDragon => CCoreCardWordsType::RedDragon,
                    v2_better::shared::PMJCardWordsType::South => CCoreCardWordsType::South,
                    v2_better::shared::PMJCardWordsType::West => CCoreCardWordsType::West,
                    v2_better::shared::PMJCardWordsType::WhiteDragon => {
                        CCoreCardWordsType::WhiteDragon
                    }
                }),
            },
        }
    }
}

impl Display for CCoreCardType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&match self {
            Self::Dots(num) => {
                format!("{}筒", num)
            }
            Self::Flower(flower) => flower.to_string(),
            Self::Line(num) => {
                format!("{}條", num)
            }
            Self::TenThousand(num) => {
                format!("{}萬", num)
            }
            Self::Words(word) => word.to_string(),
        })
    }
}
impl Display for CCoreCardFlowerType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Spring => "春",
            Self::Summer => "夏",
            Self::Fall => "秋",
            Self::Winter => "冬",
            Self::Plum => "梅",
            Self::Orchid => "蘭",
            Self::Bamboo => "竹",
            Self::Chrysanthemum => "菊",
        })
    }
}
impl std::fmt::Display for CCoreCardWordsType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::East => "東",
            Self::South => "南",
            Self::West => "西",
            Self::North => "北",
            Self::RedDragon => "中",
            Self::GreenDragon => "青發",
            Self::WhiteDragon => "白板",
        })
    }
}

#[derive(Debug, Clone)]
pub enum CCorePlayerGameActions {
    ///抽牌
    GetCard,
    ///丟牌
    ThrowCard(CCoreCard),
    ///吃
    Eat {
        with: (CCoreCard, CCoreCard),
        eat_card: CCoreCard,
    },
    ///碰
    Triplet {
        with: (CCoreCard, CCoreCard),
        triplet_card: CCoreCard,
    },
    ///明槓
    ExposedKong {
        with: (CCoreCard, CCoreCard, CCoreCard),
        kong_card: CCoreCard,
    },
    ///暗槓
    ConcealedKong {
        with: (CCoreCard, CCoreCard, CCoreCard),
        kong_card: CCoreCard,
    },
    ///補花
    ReplaceFlower(CCoreCard),
}

impl CCorePlayerGameActions {
    pub fn is_get_card(&self) -> bool {
        matches!(self, Self::GetCard)
    }
    pub fn is_throw_card(&self) -> bool {
        matches!(self, Self::ThrowCard(_))
    }
    pub fn is_eat(&self) -> bool {
        matches!(
            self,
            Self::Eat {
                with: _,
                eat_card: _
            }
        )
    }
    pub fn is_triplet(&self) -> bool {
        matches!(
            self,
            Self::Triplet {
                with: _,
                triplet_card: _
            }
        )
    }
    pub fn is_exposed_kong(&self) -> bool {
        matches!(
            self,
            Self::ExposedKong {
                with: _,
                kong_card: _
            }
        )
    }
    pub fn is_concealed_kong(&self) -> bool {
        matches!(
            self,
            Self::ConcealedKong {
                with: _,
                kong_card: _
            }
        )
    }
    pub fn is_replace_flower(&self) -> bool {
        matches!(self, Self::ReplaceFlower(_))
    }
}

impl ClientCore {
    pub fn game_state(&self) -> GMState {
        self.gamemode_state.clone()
    }
    pub fn connect(server_url: String) -> Result<Self, error::CCError> {
        let uri: url::Url = url::Url::parse(&server_url).map_err(|e| error::CCError {
            kind: error::CCErrKinds::Url(e),
        })?;
        let host = uri.host_str().ok_or(error::CCError::new_unknown())?;
        let port = uri.port().ok_or(error::CCError::new_unknown())?;
        let tcp_stream = net::TcpStream::connect((host, port))
            .map_err(|e| error::CCError::new(error::CCErrKinds::Io(e)))?;
        match tcp_stream.set_nodelay(true) {
            Ok(_) => {}
            Err(e) => {
                warn!("connect: set_nodelay: {}", e);
            }
        }
        match tcp_stream.set_read_timeout(Some(time::Duration::from_secs(4))) {
            Ok(_) => {}
            Err(e) => {
                warn!("connect: set_read_timeout: {}", e);
            }
        }
        match tcp_stream.set_write_timeout(Some(time::Duration::from_secs(5))) {
            Ok(_) => {}
            Err(e) => {
                warn!("connect: set_write_timeout: {}", e);
            }
        }
        match tungstenite::client::client(uri.to_string(), tcp_stream) {
            Ok((orig_ws, _resp)) => {
                debug!("connect: websocket 連線成功。");
                let mut ccore = Self {
                    ws: WebsocketConnection::new(orig_ws),
                    tasks: Vec::new(),
                    gamemode_state: GMState::HomePage,
                };
                ccore.send_first_msg_req();
                Result::Ok(ccore)
            }
            Err(e) => {
                warn!("connect: ws connect error: {}", e);
                Result::Err(error::CCError {
                    kind: error::CCErrKinds::HandShakeError,
                })
            }
        }
    }

    fn send_first_msg_req(&mut self) {
        let thread_ws = self.ws.clone();
        let handle = thread::spawn(move || {
            trace!("正在嘗試傳送初連接訊息");
            let req_text = serde_json::to_string(&pmj_shared::shared::ClientConnectRequestType {
                app_name: String::from("positive_mahjong"),
                client: String::from("pmj_client"),
            })
            .unwrap();
            match thread_ws
                .write_sender
                .send(tungstenite::Message::Text(req_text.into()))
            {
                Ok(_) => {
                    debug!("已傳送初連結訊息，等待伺服器回應...");
                    Result::Ok(None)
                }
                Err(e) => {
                    warn!("error: {}", e);
                    Result::Err(error::CCError {
                        kind: error::CCErrKinds::FirstMsgSendError,
                    })
                }
            }
        });
        self.tasks.push(ClientTask {
            kind: CTaskKinds::SendFirstMsgReq,
            handle,
        });
    }

    fn read_first_msg_resp(&mut self) {
        let thread_ws = self.ws.clone();
        let handle = thread::spawn(move || {
            loop {
                match thread_ws.read_sender.send(()) {
                    Ok(_) => {
                        match thread_ws.read_result_receiver.recv() {
                            Ok(msg) => {
                                debug!("read_first_msg_resp: msg={:?}", msg);
                                match msg {
                                    tungstenite::Message::Text(text) => {
                                        match serde_json::from_str::<
                                            pmj_shared::shared::ServerConnectResponceType,
                                        >(
                                            text.as_ref()
                                        ) {
                                            Ok(tmsg) => {
                                                if !tmsg.too_many_player {
                                                    return Result::Ok(Some(
                                                        CTaskResult::ReadFirstmsgResp {
                                                            player_id: tmsg.player_id.unwrap(),
                                                            gamemode: tmsg.gamemode,
                                                        },
                                                    ));
                                                } else {
                                                    return Result::Err(error::CCError {
                                                        kind: error::CCErrKinds::Other,
                                                    });
                                                }
                                            }
                                            Err(e) => {
                                                error!("read_first_msg_resp: {}", e);
                                                return Result::Err(error::CCError {
                                                    kind: error::CCErrKinds::Other,
                                                });
                                            }
                                        }
                                    }
                                    tungstenite::Message::Ping(_) => {}
                                    tungstenite::Message::Pong(_) => {}
                                    _ => {
                                        //TODO: Binary Support
                                        return Result::Err(error::CCError {
                                            kind: error::CCErrKinds::Other,
                                        });
                                    }
                                }
                            }
                            Err(e) => {
                                error!("read_first_msg_resp: {}", e);
                                return Result::Err(error::CCError {
                                    kind: error::CCErrKinds::Other,
                                });
                            }
                        }
                    }
                    Err(e) => {
                        error!("read_first_msg_resp: {}", e);
                        return Result::Err(error::CCError {
                            kind: error::CCErrKinds::Other,
                        });
                    }
                }
            }
        });
        self.tasks.push(ClientTask {
            kind: CTaskKinds::ReadFirstMsgResp,
            handle,
        });
    }

    fn ping_pong_thread(&mut self) {
        let thread_ws = self.ws.clone();
        let handle = thread::spawn(move || {
            loop {
                match thread_ws
                    .write_sender
                    .send(tungstenite::Message::Ping(tungstenite::Bytes::new()))
                {
                    Ok(_) => {
                        thread::sleep(time::Duration::from_secs(3));
                    }
                    Err(e) => {
                        error!("ping: {}", e);
                        thread::sleep(time::Duration::from_secs(1));
                        return Result::Err(error::CCError {
                            kind: error::CCErrKinds::Other,
                        });
                    }
                }
            }
        });
        self.tasks.push(ClientTask {
            kind: CTaskKinds::PingPong,
            handle,
        });
    }

    pub fn player_game_action(&mut self, game_action: CCorePlayerGameActions) {
        let thread_ws = self.ws.clone();
        let thread_action = game_action.clone();
        let thread_gms = self.gamemode_state.clone();
        let handle = thread::spawn(move || {
            let client_msg = match thread_gms {
                GMState::V2Better(_) => &pmj_gamemodes::v2_better::shared::ClientMessage::GameMsg(
                    pmj_gamemodes::v2_better::shared::ClientGameMsg::Pga(match thread_action {
                        CCorePlayerGameActions::ConcealedKong { with, kong_card } => {
                            v2_better::shared::PlayerGameActions::ConcealedKong {
                                with: (
                                    match with.0 {
                                        CCoreCard::V2Better(card) => card,
                                    },
                                    match with.1 {
                                        CCoreCard::V2Better(card) => card,
                                    },
                                    match with.2 {
                                        CCoreCard::V2Better(card) => card,
                                    },
                                ),
                                kong_card: match kong_card {
                                    CCoreCard::V2Better(card) => card,
                                },
                            }
                        }
                        CCorePlayerGameActions::GetCard => {
                            v2_better::shared::PlayerGameActions::GetCard
                        }
                        CCorePlayerGameActions::Eat { with, eat_card } => {
                            v2_better::shared::PlayerGameActions::Eat {
                                with: (
                                    match with.0 {
                                        CCoreCard::V2Better(card) => card,
                                    },
                                    match with.1 {
                                        CCoreCard::V2Better(card) => card,
                                    },
                                ),
                                eat_card: match eat_card {
                                    CCoreCard::V2Better(card) => card,
                                },
                            }
                        }
                        CCorePlayerGameActions::ExposedKong { with, kong_card } => {
                            v2_better::shared::PlayerGameActions::ExposedKong {
                                with: (
                                    match with.0 {
                                        CCoreCard::V2Better(card) => card,
                                    },
                                    match with.1 {
                                        CCoreCard::V2Better(card) => card,
                                    },
                                    match with.2 {
                                        CCoreCard::V2Better(card) => card,
                                    },
                                ),
                                kong_card: match kong_card {
                                    CCoreCard::V2Better(card) => card,
                                },
                            }
                        }
                        CCorePlayerGameActions::ReplaceFlower(card) => {
                            v2_better::shared::PlayerGameActions::ReplaceFlower(match card {
                                CCoreCard::V2Better(card) => card,
                            })
                        }
                        CCorePlayerGameActions::ThrowCard(card) => {
                            v2_better::shared::PlayerGameActions::ThrowCard(match card {
                                CCoreCard::V2Better(card) => card,
                            })
                        }
                        CCorePlayerGameActions::Triplet { with, triplet_card } => {
                            v2_better::shared::PlayerGameActions::Triplet {
                                with: (
                                    match with.0 {
                                        CCoreCard::V2Better(card) => card,
                                    },
                                    match with.1 {
                                        CCoreCard::V2Better(card) => card,
                                    },
                                ),
                                triplet_card: match triplet_card {
                                    CCoreCard::V2Better(card) => card,
                                },
                            }
                        }
                    }),
                ),
                GMState::HomePage => {
                    panic!("wrong GMState::HomePage!");
                }
            };
            let req_text = serde_json::to_string(client_msg).unwrap();
            match thread_ws
                .write_sender
                .send(tungstenite::Message::Text(req_text.into()))
            {
                Ok(_) => Result::Ok(None),
                Err(e) => {
                    warn!("error: {}", e);
                    Result::Err(error::CCError {
                        kind: error::CCErrKinds::Other,
                    })
                }
            }
        });
        self.tasks.push(ClientTask {
            kind: CTaskKinds::DoPlayerGameAction(game_action),
            handle,
        });
    }

    pub fn process_task(&mut self) {
        let mut task_index = 0;
        loop {
            if task_index >= self.tasks.len() {
                break;
            } else {
                match self.tasks.get(task_index) {
                    Some(task_ref) => {
                        if task_ref.handle.is_finished() {
                            let task = self.tasks.remove(task_index);
                            match task.handle.join() {
                                Ok(task_result) => {
                                    match task_result {
                                        Ok(ctr) => {
                                            match task.kind {
                                                CTaskKinds::DoPlayerGameAction(pga) => {
                                                    info!("process_task: PGA sucessful: {:?}", pga);
                                                }
                                                CTaskKinds::ReadWsMsg => {
                                                    let server_msg = {
                                                        match ctr.unwrap() {
                                                    CTaskResult::ReadWebsocketMsgV2Better(server_msg)=>{server_msg}
                                                    _ => { panic!("ctr not match!"); }
                                                }
                                                    };
                                                    info!("server_msg: {:?}", server_msg);
                                                    match server_msg {
                                                pmj_gamemodes::v2_better::shared::ServerMessage::RoomMsg(room_msg) => {
                                                    match self.gamemode_state {
                                                        GMState::V2Better(ref mut state_v2) => {
                                                                    state_v2.room_msgs.push((
                                                                        (state_v2.room_msgs.len() as u64) +1,
                                                                        room_msg
                                                                    ));
                                                                }
                                                        GMState::HomePage => {
                                                                    error!("????????????");
                                                                    panic!("????????????");
                                                                }
                                                            }
                                                        }
                                                pmj_gamemodes::v2_better::shared::ServerMessage::GameMsg(game_msg) =>{
                                                    match self.gamemode_state {
                                                        GMState::V2Better(ref mut state_v2) => {
                                                                    match game_msg {
                                                                        pmj_gamemodes::v2_better::shared::ServerGameMsg::GameStart => {
                                                                            state_v2.game_events.push(
                                                                                ((state_v2.game_events.len() as u64) +1,
                                                                                    CCoreGameEvents::GameStart)
                                                                            );
                                                                        }
                                                                        pmj_gamemodes::v2_better::shared::ServerGameMsg::ChangedTurn(player_turn) => {
                                                                            state_v2.game_events.push(
                                                                                ((state_v2.game_events.len() as u64) +1,
                                                                                    CCoreGameEvents::ChangeTurn(player_turn))
                                                                            );
                                                                            state_v2.player_turn = Some(player_turn);
                                                                        }
                                                                        pmj_gamemodes::v2_better::shared::ServerGameMsg::Error(_e) => { todo!("not support yet")}
                                                                        pmj_gamemodes::v2_better::shared::ServerGameMsg::GameFinish => {
                                                                            state_v2.game_events.push(
                                                                                ((state_v2.game_events.len() as u64) +1,
                                                                                    CCoreGameEvents::GameFinish)
                                                                            );
                                                                        }
                                                                        pmj_gamemodes::v2_better::shared::ServerGameMsg::GetCard(card) => {
                                                                            state_v2.game_events.push(
                                                                                ((state_v2.game_events.len() as u64) +1,
                                                                                    CCoreGameEvents::GetCard(CCoreCard::V2Better(card)))
                                                                            );
                                                                        }
                                                                        pmj_gamemodes::v2_better::shared::ServerGameMsg::HandCardChange(hand_card) => {
                                                                            let ccore_cards = hand_card.into_iter().map(|card|{CCoreCard::V2Better(card)}).collect::<Vec<CCoreCard>>();
                                                                            state_v2.game_events.push(
                                                                                ((state_v2.game_events.len() as u64) +1,
                                                                                    CCoreGameEvents::HandCardChange(ccore_cards.clone()))
                                                                            );
                                                                            state_v2.cards = ccore_cards;
                                                                        }
                                                                        pmj_gamemodes::v2_better::shared::ServerGameMsg::PlayerAction(player, action) => {
                                                                            state_v2.game_events.push(
                                                                                ((state_v2.game_events.len() as u64) +1,
                                                                                    CCoreGameEvents::PlayerAction(player, match action {
                                                                                        v2_better::shared::PlayerGameActions::ConcealedKong { with, kong_card } => {
                                                                                            CCorePlayerGameActions::ConcealedKong { with: (CCoreCard::V2Better(with.0), CCoreCard::V2Better(with.1), CCoreCard::V2Better(with.2)), kong_card: CCoreCard::V2Better(kong_card) }
                                                                                        }
                                                                                        v2_better::shared::PlayerGameActions::Eat { with, eat_card }=>{
                                                                                            CCorePlayerGameActions::Eat { with: (CCoreCard::V2Better(with.0), CCoreCard::V2Better(with.1)), eat_card: CCoreCard::V2Better(eat_card) }
                                                                                        }
                                                                                        v2_better::shared::PlayerGameActions::ExposedKong { with, kong_card }=>{
                                                                                            CCorePlayerGameActions::ExposedKong { with: (CCoreCard::V2Better(with.0),CCoreCard::V2Better(with.1),CCoreCard::V2Better(with.2)), kong_card: CCoreCard::V2Better(kong_card) }
                                                                                        }
                                                                                        v2_better::shared::PlayerGameActions::GetCard=>{
                                                                                            CCorePlayerGameActions::GetCard
                                                                                        }
                                                                                        v2_better::shared::PlayerGameActions::ReplaceFlower(card)=>{
                                                                                            CCorePlayerGameActions::ReplaceFlower(CCoreCard::V2Better(card))
                                                                                        }
                                                                                        v2_better::shared::PlayerGameActions::ThrowCard(card)=>{
                                                                                            CCorePlayerGameActions::ThrowCard(CCoreCard::V2Better(card))
                                                                                        }
                                                                                        v2_better::shared::PlayerGameActions::Triplet { with, triplet_card }=>{
                                                                                            CCorePlayerGameActions::Triplet { with: (CCoreCard::V2Better(with.0), CCoreCard::V2Better(with.1)), triplet_card: CCoreCard::V2Better(triplet_card) }
                                                                                        }
                                                                                    }))
                                                                            );
                                                                        }
                                                                    }
                                                                }
                                                                GMState::HomePage => {
                                                                    error!("????????????");
                                                                    panic!("????????????");
                                                                }
                                                            }
                                                        }
                                                    }
                                                    self.read_ws_msg();
                                                }
                                                CTaskKinds::SendFirstMsgReq => {
                                                    self.read_first_msg_resp();
                                                    break;
                                                }
                                                CTaskKinds::PingPong => {
                                                    warn!("task ping finished sucessful?");
                                                    self.ping_pong_thread();
                                                    break;
                                                }
                                                CTaskKinds::ReadFirstMsgResp => {
                                                    info!(
                                                        "process_task: Task(CTaskKinds::ReadFirstMsgResp) finish sucessful"
                                                    );
                                                    let player_id = {
                                                        match ctr.unwrap(){
                                                CTaskResult::ReadFirstmsgResp { player_id, gamemode } => {
                                                    match gamemode {
                                                        pmj_shared::shared::GameModes::V2Better => {
                                                            player_id
                                                        }
                                                        _ => {
                                                            todo!("not support yet");
                                                        }
                                                    }
                                                }
                                                _ => {
                                                    panic!("ctr not match!");
                                                }
                                            }
                                                    };
                                                    self.gamemode_state =
                                                        GMState::V2Better(V2BetterState {
                                                            player_id,
                                                            cards: Vec::new(),
                                                            player_turn: None,
                                                            game_events: Vec::new(),
                                                            room_msgs: Vec::new(),
                                                        });
                                                    self.ping_pong_thread();
                                                    self.read_ws_msg();
                                                }
                                            }
                                        }
                                        Err(e) => {
                                            error!("task {:?}: {}", task.kind, e);
                                            match task.kind {
                                                CTaskKinds::DoPlayerGameAction(pga) => {
                                                    self.player_game_action(pga);
                                                    break;
                                                }
                                                CTaskKinds::ReadWsMsg => {
                                                    self.read_ws_msg();
                                                    break;
                                                }
                                                CTaskKinds::SendFirstMsgReq => {
                                                    self.send_first_msg_req();
                                                    break;
                                                }
                                                CTaskKinds::ReadFirstMsgResp => {
                                                    self.read_first_msg_resp();
                                                    break;
                                                }
                                                CTaskKinds::PingPong => {
                                                    self.ping_pong_thread();
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                }
                                Err(e) => {
                                    error!("task {:?}: {:?}", task.kind, e);
                                    match task.kind {
                                        CTaskKinds::DoPlayerGameAction(pga) => {
                                            self.player_game_action(pga);
                                            task_index += 1;
                                        }
                                        CTaskKinds::ReadWsMsg => {
                                            self.read_ws_msg();
                                            task_index += 1;
                                        }
                                        CTaskKinds::SendFirstMsgReq => {
                                            self.send_first_msg_req();
                                            task_index += 1;
                                        }
                                        CTaskKinds::ReadFirstMsgResp => {
                                            self.read_first_msg_resp();
                                            task_index += 1;
                                        }
                                        CTaskKinds::PingPong => {
                                            self.ping_pong_thread();
                                            task_index += 1;
                                        }
                                    }
                                }
                            }
                        } else {
                            debug!("task not finish");
                            task_index += 1;
                        }
                    }
                    None => {
                        break;
                    }
                }
            }
        }
    }

    fn read_ws_msg(&mut self) {
        let thread_ws = self.ws.clone();
        let handle = thread::spawn(move || {
            loop {
                match thread_ws.read_sender.send(()) {
                    Ok(_) => match thread_ws.read_result_receiver.recv() {
                        Ok(msg) => match msg {
                            tungstenite::Message::Text(text) => {
                                match serde_json::from_str::<
                                    pmj_gamemodes::v2_better::shared::ServerMessage,
                                >(text.as_ref())
                                {
                                    Ok(tmsg) => {
                                        return Result::Ok(Some(
                                            CTaskResult::ReadWebsocketMsgV2Better(tmsg),
                                        ));
                                    }
                                    Err(e) => {
                                        error!("read_ws_msg: {}", e);
                                        return Result::Err(error::CCError {
                                            kind: error::CCErrKinds::Other,
                                        });
                                    }
                                }
                            }
                            tungstenite::Message::Pong(_) => {}
                            tungstenite::Message::Ping(_) => {}
                            _ => {
                                error!("unsupport msg kind: {}", msg);
                                return Result::Err(error::CCError {
                                    kind: error::CCErrKinds::Other,
                                });
                            }
                        },
                        Err(e) => {
                            error!("read_ws_msg: {}", e);
                            return Result::Err(error::CCError {
                                kind: error::CCErrKinds::Other,
                            });
                        }
                    },
                    Err(e) => {
                        error!("read_ws_msg: {}", e);
                        return Result::Err(error::CCError {
                            kind: error::CCErrKinds::Other,
                        });
                    }
                }
            }
        });
        self.tasks.push(ClientTask {
            kind: CTaskKinds::ReadWsMsg,
            handle,
        })
    }
}
