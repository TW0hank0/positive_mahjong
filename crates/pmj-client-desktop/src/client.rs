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

use iced::{
    self, Border, Color, Length, Pixels, Task, Widget, alignment, border,
    futures::StreamExt,
    task,
    widget::{
        self, Column, Row, Stack, button, container, rule, scrollable, space, text, text_input,
    },
};
use tracing::{error, info, warn};

use pmj_desktop::{
    circular, easing,
    shared::{ButtonStyles, ContainerStyles, FONT_MATERIAL_SYMBOLS_OUTLINED, Toast, ToastManager},
};

use pmj_client_core::{ccore, error::CCErrKinds};
use pmj_shared::shared::{FONT_MATERIAL_SYMBOLS_OUTLINED_BYTES, PROJECT_NAME, PROJECT_VERSION};

pub const MEMBER_NAME: &str = "pmj-client-desktop";

#[derive(Debug)]
pub struct Client {
    server_url: String,
    scene: ClientScenes,
    theme: iced::Theme,
    toast: ToastManager,
}

#[derive(Debug)]
pub enum ClientScenes {
    Home(HomeState),
    Connecting(ConnectingState),
    Play(PlayState),
}

#[derive(Debug)]
pub struct ConnectingState {
    ccore: Option<ccore::ClientCore>,
}

#[derive(Debug)]
pub struct HomeState {
    try_connecting_server: bool,
}

#[derive(Debug)]
pub struct PlayState {
    is_start: bool,
    player_id: u8,
    hand_cards: PreferredHandCards,
    selected_cards: Vec<ccore::CCoreCard>,
    game_msgs: Vec<(u64, String)>,
    current_turn: Option<u8>,
    ccore: ccore::ClientCore,
    gm_state: ccore::GMState,
}

#[derive(Debug, Clone)]
pub enum Message {
    Home(HomeMsg),
    Connecting(ConnectingMsg),
    Play(PlayMsg),
    CCoreProcessTask,
    ToastUpdate,
}

#[derive(Debug, Clone)]
pub enum HomeMsg {
    InputServerIpChanged(String),
    VSoftKeyBoardInput(String),
    ConnectServer,
}

#[derive(Debug, Clone)]
pub enum ConnectingMsg {
    ReadResp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayMsg {
    GetCard,
    ThrowCard,
    EatCard,
    ToggleSelectCard(usize),
    PrefCardMoveBehind(usize),
    PrefCardMoveForward(usize),
}

pub const ALPHABET: [char; 26] = [
    'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R', 'S',
    'T', 'U', 'V', 'W', 'X', 'Y', 'Z',
];

#[derive(Debug)]
struct PreferredHandCards(Vec<ccore::CCoreCard>);

impl PreferredHandCards {
    pub fn move_behind(&mut self, index: usize) {
        let card = self.0.remove(index);
        self.0.insert(index + 1, card);
    }
    pub fn move_forward(&mut self, index: usize) {
        let card = self.0.remove(index);
        self.0.insert(index - 1, card);
    }
    pub fn update(&mut self, new: Vec<ccore::CCoreCard>) {
        let mut refactor_cards = Vec::new();
        for card in self.0.iter() {
            if new.contains(card) {
                refactor_cards.push(card.clone());
            }
        }
        for card in new {
            if !refactor_cards.contains(&card) {
                refactor_cards.push(card);
            }
        }
        self.0 = refactor_cards;
    }
}

impl Client {
    pub fn new() -> (Self, Task<Message>) {
        let mut toast = ToastManager::new();
        toast.add(Toast::new(format!(
            "{} - {} v{}",
            MEMBER_NAME, PROJECT_NAME, PROJECT_VERSION
        )));
        (
            Self {
                server_url: String::from("ws://"),
                scene: ClientScenes::Home(HomeState {
                    try_connecting_server: false,
                }),
                theme: iced::theme::Theme::TokyoNight,
                toast,
            },
            iced::font::load(FONT_MATERIAL_SYMBOLS_OUTLINED_BYTES)
                .discard()
                .chain(task::Task::done(Message::ToastUpdate)),
        )
    }
    pub fn update(&mut self, message: Message) -> task::Task<Message> {
        match message {
            Message::ToastUpdate => {
                self.toast.process();
            }
            Message::CCoreProcessTask => {
                {
                    match self.scene {
                        ClientScenes::Play(ref mut play_state) => {
                            play_state.ccore.process_task();
                            play_state.gm_state = play_state.ccore.game_state();
                            match play_state.gm_state {
                                pmj_client_core::ccore::GMState::HomePage => {
                                    let msg = String::from("warn GMState");
                                    warn!(msg);
                                    self.toast.add(Toast::new(msg).set_warning());
                                }
                                pmj_client_core::ccore::GMState::V2Better(ref gms_v2) => {
                                    play_state.current_turn = gms_v2.player_turn;
                                    play_state.player_id = gms_v2.player_id;
                                    if (!play_state.is_start)
                                        && gms_v2.game_events.iter().any(|(_, event)| {
                                            matches!(event, ccore::CCoreGameEvents::GameStart)
                                        })
                                    {
                                        play_state.is_start = true;
                                    }
                                    play_state.hand_cards.update(gms_v2.cards.clone());
                                    {
                                        play_state.selected_cards = play_state
                                            .selected_cards
                                            .iter()
                                            .filter(|card| gms_v2.cards.contains(card))
                                            .cloned()
                                            .collect();
                                    }
                                    play_state.game_msgs.clear();
                                    for (msgid, gmsg) in gms_v2.game_events.clone().iter() {
                                        play_state.game_msgs.push((
                                            *msgid,
                                            match gmsg {
                                                ccore::CCoreGameEvents::ChangeTurn(turn_player) => {
                                                    format!("Turn: {}", turn_player)
                                                }
                                                ccore::CCoreGameEvents::GameStart => {
                                                    "Game Start".to_string()
                                                }
                                                ccore::CCoreGameEvents::GameFinish => {
                                                    "Game Finish".to_string()
                                                }
                                                ccore::CCoreGameEvents::GetCard(card) => {
                                                    format!("Get card: {:?}", card)
                                                }
                                                _ => {
                                                    format!("{:?}", gmsg)
                                                }
                                            },
                                        ));
                                    }
                                }
                            }
                            // return iced::Task::done(Message::CCoreProcessTask);
                        }
                        _ => {
                            let msg = String::from("warn scene");
                            warn!(msg);
                            self.toast.add(Toast::new(msg));
                        }
                    }
                }
            }
            Message::Connecting(connecting_msg) => match self.scene {
                ClientScenes::Connecting(ref mut connecting_state) => match connecting_msg {
                    ConnectingMsg::ReadResp => {
                        let mut ccore: ccore::ClientCore = connecting_state.ccore.take().unwrap();
                        ccore.process_task();
                        let gm_state = ccore.game_state();
                        match gm_state.clone() {
                            ccore::GMState::HomePage => {
                                connecting_state.ccore = Some(ccore);
                                return Task::done(Message::Connecting(ConnectingMsg::ReadResp));
                            }
                            pmj_client_core::ccore::GMState::V2Better(gms_v2) => {
                                self.toast.add(Toast::from("Connected to server."));
                                self.scene = ClientScenes::Play(PlayState {
                                    is_start: false,
                                    hand_cards: PreferredHandCards(Vec::with_capacity(20)),
                                    game_msgs: Vec::with_capacity(20),
                                    current_turn: None,
                                    ccore,
                                    gm_state,
                                    player_id: gms_v2.player_id,
                                    selected_cards: Vec::new(),
                                });
                                return task::Task::done(Message::CCoreProcessTask);
                            }
                        }
                    }
                },
                _ => {
                    let msg = String::from("wrong scene");
                    warn!(msg);
                    self.toast.add(Toast::new(msg).set_warning());
                }
            },
            Message::Home(home_message) => match self.scene {
                ClientScenes::Home(ref mut home_state) => match home_message {
                    HomeMsg::InputServerIpChanged(server_ip) => {
                        if home_state.try_connecting_server {
                            let msg = String::from("已有正在嘗試連接的伺服器！");
                            warn!(msg);
                            self.toast.add(Toast::new(msg).set_warning())
                        } else {
                            self.server_url = server_ip;
                        }
                    }

                    HomeMsg::VSoftKeyBoardInput(key) => {
                        if home_state.try_connecting_server {
                            let msg = String::from("已有正在嘗試連接的伺服器！");
                            warn!(msg);
                            self.toast.add(Toast::new(msg).set_warning());
                        } else {
                            if key == "backspace" || key == "\u{e14a}" {
                                self.server_url.pop();
                            } else {
                                self.server_url.push_str(&key);
                            }
                        }
                    }
                    HomeMsg::ConnectServer => {
                        if self.server_url.is_empty() {
                            let msg = String::from("未輸入伺服器地址！");
                            warn!(msg);
                            self.toast.add(Toast::new(msg).set_warning());
                        } else if home_state.try_connecting_server {
                            let msg = String::from("已有正在嘗試連接的伺服器！");
                            warn!(msg);
                            self.toast.add(Toast::new(msg).set_warning());
                        } else {
                            {
                                let msg = format!("正在連接伺服器：{}", self.server_url.clone());
                                info!(msg);
                                self.toast.add(Toast::new(msg));
                            }
                            home_state.try_connecting_server = true;
                            match ccore::ClientCore::connect(self.server_url.clone()) {
                                Ok(ccore) => {
                                    self.scene = ClientScenes::Connecting(ConnectingState {
                                        ccore: Some(ccore),
                                    });
                                    return task::Task::done(Message::Connecting(
                                        ConnectingMsg::ReadResp,
                                    ));
                                }
                                Err(e) => {
                                    home_state.try_connecting_server = false;
                                    let msg = match e.kind {
                                        CCErrKinds::Url(url_err) => {
                                            format!("地址解析錯誤：{:?}", url_err)
                                        }
                                        CCErrKinds::Unknown => String::from("未知錯誤"),
                                        _ => {
                                            format!("錯誤：{}", e)
                                        }
                                    };
                                    error!(msg);
                                    self.toast.add(
                                        Toast::new(msg)
                                            .set_error()
                                            .set_title(String::from("Failed to connect server!")),
                                    );
                                }
                            }
                        }
                    }
                },
                _ => {
                    let msg = String::from("wrong scene");
                    warn!(msg);
                    self.toast.add(Toast::new(msg).set_warning());
                }
            },
            Message::Play(play_base_message) => match self.scene {
                ClientScenes::Play(ref mut play_state) => match play_base_message {
                    PlayMsg::ToggleSelectCard(card_index) => {
                        if play_state
                            .selected_cards
                            .contains(play_state.hand_cards.0.get(card_index).unwrap())
                        {
                            play_state.selected_cards.remove(card_index);
                        } else {
                            play_state
                                .selected_cards
                                .push(play_state.hand_cards.0.get(card_index).unwrap().clone());
                        }
                    }
                    PlayMsg::GetCard => {
                        play_state
                            .ccore
                            .player_game_action(ccore::CCorePlayerGameActions::GetCard);
                    }
                    PlayMsg::ThrowCard => {
                        if play_state.selected_cards.len() == 1 {
                            play_state.ccore.player_game_action(
                                ccore::CCorePlayerGameActions::ThrowCard(
                                    play_state.selected_cards.first().unwrap().clone(),
                                ),
                            );
                        } else {
                            self.toast.add(Toast::new(String::from("ThrowCard: play_state.selected_cards.len() != 1, does nothing!")).set_warning());
                        }
                    }
                    PlayMsg::EatCard => {
                        if play_state.selected_cards.len() == 2 {
                            play_state.ccore.player_game_action(
                                ccore::CCorePlayerGameActions::Eat((
                                    play_state.selected_cards.first().unwrap().clone(),
                                    play_state.selected_cards.get(1).unwrap().clone(),
                                )),
                            );
                        } else {
                            self.toast.add(Toast::new(String::from("ThrowCard: play_state.selected_cards.len() != 2, does nothing!")).set_warning());
                        }
                    }
                    PlayMsg::PrefCardMoveBehind(index) => {
                        play_state.hand_cards.move_behind(index);
                    }
                    PlayMsg::PrefCardMoveForward(index) => {
                        play_state.hand_cards.move_forward(index);
                    }
                },
                _ => {
                    let msg = String::from("wrong scene");
                    warn!(msg);
                    self.toast.add(Toast::new(msg).set_warning());
                }
            },
        }
        iced::task::Task::none()
    }

    pub fn view(&self) -> impl iced::Widget<Message> {
        let content = match self.scene {
            ClientScenes::Home(ref home_state) => {
                // 標題欄
                let title_bar = pmj_desktop::shared::title_bar(MEMBER_NAME);
                // 伺服器地址輸入處理
                let ip_input = {
                    Row::with_children([
                        text_input("輸入伺服器地址...", &self.server_url)
                            .on_input(|content| {
                                Message::Home(HomeMsg::InputServerIpChanged(content))
                            })
                            .on_submit(Message::Home(HomeMsg::ConnectServer))
                            .size(Pixels::from(24))
                            .line_height(text::LineHeight::Relative(1.5))
                            .style(|t: &iced::Theme, s: text_input::Status| {
                                let mut style = text_input::default(t, s);
                                style.border.radius = iced::border::radius(6);
                                style
                            })
                            .boxed(),
                        button(text("連線").size(24))
                            .on_press(Message::Home(HomeMsg::ConnectServer))
                            .style(ButtonStyles::PrimaryRounded.style())
                            .boxed(),
                    ])
                    .width(Length::Fill)
                    .spacing(5)
                };
                // 虛擬鍵盤
                let vsoft_keyboard = {
                    let vsoft_btn = |key: String| {
                        button(
                            if key == "backspace" || key == "\u{e14a}" {
                                text("\u{e14a}").font(FONT_MATERIAL_SYMBOLS_OUTLINED)
                            } else {
                                text(key.clone())
                            }
                            .size(Pixels::from(28))
                            .align_x(text::Alignment::Center)
                            .align_y(alignment::Vertical::Center),
                        )
                        .height(Length::Shrink)
                        .width(Length::Shrink)
                        .on_press(Message::Home(HomeMsg::VSoftKeyBoardInput(key)))
                        .style(ButtonStyles::PrimaryRounded.style())
                    };
                    Column::with_children([
                        (0..=9)
                            .fold(Row::new().spacing(5), |layout, i| {
                                layout.push(vsoft_btn(i.to_string()).boxed())
                            })
                            .boxed(),
                        ALPHABET
                            .iter()
                            .fold(Row::new().spacing(5), |layout, i| {
                                layout.push(vsoft_btn(i.to_string()).boxed())
                            })
                            .boxed(),
                        [":", "[", "]", ".", "/", "backspace"]
                            .iter()
                            .fold(Row::new().spacing(5), |layout, i| {
                                layout.push(vsoft_btn(i.to_string()).boxed())
                            })
                            .boxed(),
                    ])
                    .spacing(4)
                    .align_x(alignment::Horizontal::Center)
                };
                let content_home = scrollable(
                    Column::with_children([
                        title_bar.boxed(),
                        ip_input.boxed(),
                        vsoft_keyboard.boxed(),
                    ])
                    .width(Length::Fill)
                    .padding(10)
                    .spacing(7),
                );
                //
                if home_state.try_connecting_server {
                    Stack::with_children([
                        widget::opaque(content_home).boxed(),
                        self.loading_spinner().boxed(),
                    ])
                    .boxed()
                } else {
                    content_home.boxed()
                }
            }
            ClientScenes::Connecting(ref _connecting_state) => self.loading_spinner().boxed(),
            ClientScenes::Play(ref play_state) => {
                let info_bar = {
                    Row::with_children([
                        text(format!("伺服器地址：{}", self.server_url.clone())).boxed(),
                        text(format!(
                            "玩家識別碼：{}",
                            (match play_state.gm_state {
                                pmj_client_core::ccore::GMState::HomePage => {
                                    warn!("view: 資料錯誤");
                                    "資料錯誤".to_string()
                                }
                                pmj_client_core::ccore::GMState::V2Better(ref gms_v2) => {
                                    gms_v2.player_id.to_string()
                                }
                            })
                        ))
                        .boxed(),
                        if play_state.is_start {
                            text(format!(
                                "目前回合：{}",
                                match play_state.current_turn {
                                    Some(turn) => {
                                        turn.to_string()
                                    }
                                    None => {
                                        warn!("view: play_state.current_turn => None");
                                        String::from("None")
                                    }
                                }
                            ))
                            .boxed()
                        } else {
                            space().boxed()
                        },
                    ])
                    .spacing(15)
                    .width(Length::Fill)
                    .padding(7)
                };
                let ctr_bar = {
                    let gmsg_bar = scrollable(if play_state.is_start {
                        play_state
                            .game_msgs
                            .iter()
                            .fold(Column::new(), |layout, (gmsg_id, gmsg)| {
                                layout.push(
                                    container(
                                        Row::new()
                                            .spacing(30)
                                            .push(
                                                text(gmsg_id.to_string())
                                                    .size(17)
                                                    .style(|t: &iced::Theme| {
                                                        let p = t.palette();
                                                        text::Style {
                                                            color: Some(p.primary.base.color),
                                                            ..Default::default()
                                                        }
                                                    })
                                                    .boxed(),
                                            )
                                            .push(text(gmsg.clone()).size(16).boxed()),
                                    )
                                    .padding(3)
                                    .style(|t: &iced::Theme| {
                                        let p = t.palette();
                                        container::Style {
                                            border: border::Border {
                                                radius: border::radius(10),
                                                width: 1.2,
                                                color: p.background.weak.color,
                                            },
                                            text_color: Some(p.background.base.text),
                                            ..Default::default()
                                        }
                                    })
                                    .boxed(),
                                )
                            })
                            .boxed()
                    } else {
                        space().width(Length::FillPortion(3)).boxed()
                    })
                    .height(Length::Fill)
                    .width(Length::FillPortion(3))
                    .direction(scrollable::Direction::Vertical(
                        scrollable::Scrollbar::new()
                            .margin(3)
                            .spacing(5)
                            .width(3)
                            .scroller_width(6),
                    ));
                    let rmsg_bar = {
                        scrollable(
                        match play_state.gm_state {
                            pmj_client_core::ccore::GMState::HomePage => {
                                text("view: warn GMState").boxed()
                            }
                            pmj_client_core::ccore::GMState::V2Better(ref gms_v2) => {
                                gms_v2.room_msgs.iter().fold(Column::new()
                                    .height(Length::Fill)
                                    .width(Length::FillPortion(2)).spacing(10), |layout, (rmsg_num, rmsg)| {
                                        let (said_player, said_text) = match rmsg {
                                            pmj_gamemodes::v2_better::shared::ServerRoomMsg::PlayerSay(
                                                said_player,
                                                said_text,
                                            ) => (format!("玩家 @{}", said_player), said_text),
                                            pmj_gamemodes::v2_better::shared::ServerRoomMsg::RootSay(
                                                said_text,
                                            ) => (String::from("房主 @Root"), said_text),
                                        };
                                        layout.push(Row::with_children([
                                            text(rmsg_num)
                                                .size(18)
                                                .style(|t: &iced::Theme| {
                                                    let p = t.palette();
                                                    text::Style {
                                                        color: Some(p.primary.base.color),
                                                        ..Default::default()
                                                    }
                                                }).boxed(),
                                            text(said_player).size(16).boxed(),
                                            text("\u{e5c8}")
                                                .font(FONT_MATERIAL_SYMBOLS_OUTLINED)
                                                .size(14)
                                                .align_y(alignment::Vertical::Center).boxed(),
                                            text(said_text).size(16).boxed(),
                                        ]).spacing(5))
                                }).boxed()
                            }
                        }
                        )
                        .direction(scrollable::Direction::Vertical(
                            scrollable::Scrollbar::new()
                                .margin(3)
                                .spacing(5)
                                .width(3)
                                .scroller_width(6),
                        ))
                    };
                    Row::with_children([gmsg_bar.boxed(), rmsg_bar.boxed()])
                        .width(Length::Fill)
                        .height(Length::FillPortion(2))
                };
                let status_bar = if !play_state.is_start {
                    Column::with_children([text("等待遊戲開始")
                        .size(30)
                        .align_x(alignment::Horizontal::Center)
                        .align_y(alignment::Vertical::Center)
                        .height(Length::Fill)
                        .width(Length::Fill)
                        .boxed()])
                    .boxed()
                } else {
                    space().boxed()
                };
                let controller_bar = if play_state.is_start {
                    let pga_bar = container(
                        Row::with_children([
                            button("GetCard")
                                .on_press(Message::Play(PlayMsg::GetCard))
                                .style(ButtonStyles::PrimaryRounded.style())
                                .boxed(),
                            button("ThrowCard")
                                .on_press(Message::Play(PlayMsg::ThrowCard))
                                .style(ButtonStyles::PrimaryRounded.style())
                                .boxed(),
                            button("EatCard")
                                .on_press(Message::Play(PlayMsg::EatCard))
                                .style(ButtonStyles::PrimaryRounded.style())
                                .boxed(),
                        ])
                        .spacing(10)
                        .width(Length::Fill)
                        .boxed(),
                    )
                    .style(ContainerStyles::PrimaryOutlined.style());
                    let card_bar = {
                        play_state.hand_cards.0.iter().enumerate().fold(
                            Row::new().spacing(7).padding(5),
                            |layout, (card_index, card)| {
                                layout.push(
                                    button(
                                        container(
                                            Column::new()
                                                .padding(5)
                                                .width(120)
                                                .height(160)
                                                .push(
                                                    text(card.card_type().to_string())
                                                        .size(18)
                                                        .boxed(),
                                                )
                                                .push(
                                                    text(format!("第 {} 張", card.card_id()))
                                                        .height(Length::Fill)
                                                        .align_y(alignment::Vertical::Bottom)
                                                        .size(15)
                                                        .align_x(alignment::Horizontal::Right)
                                                        .boxed(),
                                                )
                                                .push(rule::horizontal(1).boxed())
                                                .push(
                                                    Row::new()
                                                        .padding(3)
                                                        .push(
                                                            button(text("<"))
                                                                .on_press_maybe(
                                                                    if card_index == 0 {
                                                                        None
                                                                    } else {
                                                                        Some(Message::Play(
                                                                    PlayMsg::PrefCardMoveForward(
                                                                        card_index,
                                                                    ),
                                                                ))
                                                                    },
                                                                )
                                                                .boxed(),
                                                        )
                                                        .push(space().width(Length::Fill).boxed())
                                                        .push(
                                                            button(text(">"))
                                                                .on_press_maybe(
                                                                    if card_index
                                                                        == (play_state
                                                                            .hand_cards
                                                                            .0
                                                                            .len()
                                                                            - 1)
                                                                    {
                                                                        None
                                                                    } else {
                                                                        Some(Message::Play(
                                                                        PlayMsg::PrefCardMoveBehind(
                                                                            card_index,
                                                                        ),
                                                                    ))
                                                                    },
                                                                )
                                                                .boxed(),
                                                        )
                                                        .boxed(),
                                                )
                                                .boxed(),
                                        )
                                        .style(|theme: &iced::Theme| {
                                            if play_state.selected_cards.contains(card) {
                                                ContainerStyles::SecondaryOutlined.style()(theme)
                                            } else {
                                                container::transparent(theme)
                                            }
                                        })
                                        .boxed(),
                                    )
                                    .style(ButtonStyles::PrimaryOutlined.style())
                                    .on_press(Message::Play(PlayMsg::ToggleSelectCard(card_index)))
                                    .boxed(),
                                )
                            },
                        )
                    };
                    scrollable(
                        container(
                            Column::with_children([pga_bar.boxed(), card_bar.boxed()])
                                .width(Length::Fill)
                                .height(Length::Fill)
                                .spacing(15),
                        )
                        .style(|t: &iced::Theme| {
                            let p = t.palette();
                            container::Style {
                                border: iced::Border {
                                    color: p.primary.base.color,
                                    width: 1.0,
                                    radius: border::Radius::new(4),
                                },
                                ..Default::default()
                            }
                        })
                        .height(Length::Shrink),
                    )
                    .direction(scrollable::Direction::Horizontal(
                        scrollable::Scrollbar::new()
                            .margin(3)
                            .spacing(5)
                            .width(3)
                            .scroller_width(6),
                    ))
                    .height(Length::Shrink)
                    .width(Length::Fill)
                    .boxed()
                } else {
                    space().boxed()
                };

                Column::with_children([
                    info_bar.boxed(),
                    ctr_bar.boxed(),
                    status_bar.boxed(),
                    controller_bar.boxed(),
                ])
                .width(Length::Fill)
                .height(Length::Fill)
                .boxed()
            }
        };
        Stack::with_children([content, self.toast.view().boxed()])
            .width(Length::Fill)
            .height(Length::Fill)
            .boxed()
    }

    fn loading_spinner(&self) -> impl iced::Widget<Message> {
        container(
            container(
                Column::with_children([
                    circular::Circular::new().easing(&easing::STANDARD).boxed(),
                    text("連線中...")
                        .size(28)
                        .style(move |theme: &iced::Theme| {
                            let ex_palette = theme.palette();
                            text::Style {
                                color: Some(ex_palette.secondary.base.text),
                                ..Default::default()
                            }
                        })
                        .align_x(alignment::Horizontal::Center)
                        .boxed(),
                ])
                .padding(10)
                .spacing(3),
            )
            .style(|theme: &iced::theme::Theme| {
                let ex_palette = theme.palette();
                let mut style = container::Style::default();
                style = style.background(iced::Background::Color(ex_palette.secondary.weak.color));
                style.border(
                    Border::default()
                        .color(ex_palette.secondary.strong.color)
                        .rounded(12)
                        .width(3),
                );
                style
            }),
        )
        .center(Length::Fill)
        .align_x(alignment::Alignment::Center)
        .align_y(alignment::Alignment::Center)
        .style(|_theme| {
            let mut style = container::Style::default();
            style = style.background(iced::Background::Color(Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.4,
            }));
            style = style.border(Border::default().width(0));
            style
        })
    }

    pub fn title(&self) -> String {
        format!("{} - {}", MEMBER_NAME, PROJECT_NAME)
    }

    pub fn theme(&self) -> iced::theme::Theme {
        self.theme.clone()
    }
    pub fn subscription(&self) -> iced::Subscription<Message> {
        iced::Subscription::run_with(matches!(self.scene, ClientScenes::Play(_)), |playing| {
            let thread_playing = *playing;
            iced::stream::channel(64, async move |mut output| {
                let (mut tx, mut rx) = iced::futures::channel::mpsc::channel(64);
                std::thread::spawn(move || {
                    loop {
                        let _ = tx.try_send(Message::CCoreProcessTask);
                        let _ = tx.try_send(Message::ToastUpdate);
                        std::thread::sleep(iced::time::Duration::from_secs_f32(0.05));
                    }
                });
                while let Some(evt) = rx.next().await {
                    if matches!(evt, Message::CCoreProcessTask) && !thread_playing {
                    } else {
                        let _ = output.try_send(evt);
                    }
                }
            })
        })
    }
}
