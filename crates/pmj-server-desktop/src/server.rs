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

//! V2Better玩法的GUI

use std::{
    net,
    sync::{Arc, RwLock},
    thread, time,
};

use iced::{
    self, Length, Task, Widget, alignment, border, widget::{Column, Row, Stack, button, container, rule, space, text, text_input},
};
use tracing::{info, warn};

use pmj_desktop::shared::{ContainerStyles, Toast, ToastManager};
use pmj_shared::shared::PROJECT_NAME;

use crate::MEMBER_NAME;

// const FONT_NOTO_SANS_REG: iced::font::Font = iced::font::Font::with_name("Noto Sans TC");

pub fn main() -> iced::Result {
    iced::application(ServerGUI::new, ServerGUI::update, ServerGUI::view)
        .title(ServerGUI::title)
        .theme(ServerGUI::theme)
        .subscription(ServerGUI::subscription)
        .settings(pmj_desktop::shared::iced_app_settings(MEMBER_NAME))
        .window(pmj_desktop::shared::iced_window_settings())
        .run()
}

#[derive(Debug, Clone)]
enum Messages {
    Home(HomeMsg),
    V2Better(V2BetterMsg),
    CopyToClipboard(String),
    NewToast(Toast),
}

#[derive(Debug, Clone)]
pub enum V2BetterMsg {
    SendRoomMsg,
    TInputRoomMsgChange(String),
    StartGame,
    FetchPlayer,
}

#[derive(Debug, Clone)]
pub enum HomeMsg {
    StartServer,
}

#[derive(Debug)]
pub enum ServerScene {
    Home,
    V2BetterServer(V2BetterState),
}

#[derive(Debug)]
pub enum GameStatus {
    Room,
    InGame,
}

#[derive(Debug)]
pub struct V2BetterState {
    backend: Arc<RwLock<pmj_gamemodes::v2_better::mode::PositiveMahjong>>,
    game_status: GameStatus,
    tinput_room_msg: String,
    local_ipv4_address: net::IpAddr,
    local_ipv6_address: net::IpAddr,
    ip_port: u16,
    players: Vec<pmj_gamemodes::v2_better::shared::PMJPlayer>,
}

#[derive(Debug)]
struct ServerGUI {
    scene: ServerScene,
    theme: iced::Theme,
    toast: ToastManager,
}

impl ServerGUI {
    fn new() -> Self {
        Self {
            scene: ServerScene::Home,
            theme: iced::Theme::TokyoNight,
            toast:ToastManager::new_and_add(MEMBER_NAME.to_string())
        }
    }

    fn update(&mut self, msg: Messages) -> iced::Task<Messages> {
        match msg {
            Messages::Home(home_msg) => match self.scene {
                ServerScene::Home => match home_msg {
                    HomeMsg::StartServer => {
                        let ip_port = pmj_shared::shared::SERVER_PORT;
                        let backend =
                            pmj_gamemodes::v2_better::mode::main_v2_better(true, ip_port).unwrap();
                        let ipv4_address = local_ip_address::local_ip().unwrap();
                        let ipv6_address = local_ip_address::local_ipv6().unwrap();
                        info!("第四代網路地址：{}", ipv4_address.to_string());
                        info!("第六代網路地址：{}", ipv6_address.to_string());
                        info!("端口：{}", ip_port);
                        self.scene = ServerScene::V2BetterServer(V2BetterState {
                            backend,
                            game_status: GameStatus::Room,
                            tinput_room_msg: String::new(),
                            local_ipv4_address: ipv4_address,
                            local_ipv6_address: ipv6_address,
                            ip_port,
                            players: Vec::new(),
                        })
                    }
                },
                ServerScene::V2BetterServer(ref _v2_state) => {
                    warn!("update: warn scene");
                }
            },
            Messages::V2Better(v2_msg) => match self.scene {
                ServerScene::Home => {
                    warn!("update: warn scene");
                }
                ServerScene::V2BetterServer(ref mut v2_state) => match v2_msg {
                    V2BetterMsg::FetchPlayer => match v2_state.backend.try_read() {
                        Ok(guard) => {
                            v2_state.players = guard.get_players_info();
                        }
                        Err(e) => {
                            warn!("update: {}", e);
                        }
                    },
                    V2BetterMsg::StartGame => {
                        let thread_backend = v2_state.backend.clone();
                        thread::spawn(move || match thread_backend.try_write() {
                            Ok(mut guard) => {
                                guard.start_game();
                            }
                            Err(e) => {
                                warn!("update: {}", e);
                            }
                        });
                        //TODO
                        v2_state.game_status = GameStatus::InGame
                    }
                    V2BetterMsg::TInputRoomMsgChange(room_msg_draft) => {
                        v2_state.tinput_room_msg = room_msg_draft;
                    }
                    V2BetterMsg::SendRoomMsg => {
                        let thread_backend = v2_state.backend.clone();
                        let msg = v2_state.tinput_room_msg.clone();
                        thread::spawn(move || {
                            loop {
                                match thread_backend.try_read() {
                                    Ok(guard) => {
                                        guard.say_root_msg(msg);
                                        break;
                                    }
                                    Err(e) => {
                                        warn!("update: {}", e);
                                        thread::sleep(time::Duration::from_millis(750));
                                    }
                                }
                            }
                        });
                        v2_state.tinput_room_msg.clear();
                    }
                },
            },
            Messages::CopyToClipboard(content) => {
                return iced::clipboard::write(content).then(|r|{
                    match r{
                        Ok(_)=>{Task::none()}
                        Err(err)=>Task::done(Messages::NewToast(Toast::new(format!("Clipboard write error: {:?}", err))))
                    }
                });
            }
            Messages::NewToast(toast) => {
                self.toast.add(toast);
            }
        }
        iced::Task::none()
    }

    fn view(&self) -> impl iced::Widget<Messages> {
        let content = match self.scene {
            ServerScene::Home => {
                let title_bar = {
                    Column::with_children([
                            Row::with_children([
                                    text("positive_mahjong")
                                        .size(28)
                                        .align_y(alignment::Vertical::Bottom)
                                        .boxed(),
                                    container(
                                        text("pmj-server-desktop")
                                            .size(20)
                                            .align_y(alignment::Vertical::Bottom),
                                    )
                                    .style(ContainerStyles::PrimaryOutlined.style())
                                    .boxed(),
                                    text(format!("v{}", pmj_shared::shared::PROJECT_VERSION))
                                        .size(20)
                                        .align_y(alignment::Vertical::Bottom)
                                        .boxed(),
                            ]).spacing(3)
                            .align_y(alignment::Vertical::Bottom)
                            .boxed(),
                            rule::horizontal(0.5).boxed(),
                        ])
                            .spacing(5)
                };
                let start_btn = {
                        button(text("Start Server"))
                            .on_press(Messages::Home(HomeMsg::StartServer))

                };
                Column::with_children([
                    title_bar.boxed(),
                    start_btn.boxed()
                ])
                .spacing(5)
                .boxed()
            }
            ServerScene::V2BetterServer(ref v2_state) => {
                let ip_bar = {

                        container(Column::with_children([
                                button(text(format!(
                                    "Ipv4: {}:{}",
                                    v2_state.local_ipv4_address, v2_state.ip_port
                                )))
                                .on_press(Messages::CopyToClipboard(format!(
                                    "{}:{}",
                                    v2_state.local_ipv4_address, v2_state.ip_port
                                )))
                                .boxed(),
                            rule::horizontal(iced::Pixels::from(1.5)).boxed(),
                                button(text(format!(
                                    "Ipv6: [{}]:{}",
                                    v2_state.local_ipv6_address, v2_state.ip_port
                                )))
                                .on_press(Messages::CopyToClipboard(format!(
                                    "[{}]:{}",
                                    v2_state.local_ipv6_address, v2_state.ip_port
                                )))
                                .boxed(),
                        ])
                        )
                            .style(ContainerStyles::PrimaryOutlined.style())
                            .padding(10)

                };
                let rmsg_bar = {

                        Row::with_children([
                                text_input("room msg by root", &v2_state.tinput_room_msg)
                                    .on_input(|content| {
                                        Messages::V2Better(V2BetterMsg::TInputRoomMsgChange(content))
                                    })
                                    .on_submit(Messages::V2Better(V2BetterMsg::SendRoomMsg))
                                    .width(Length::Fill)
                                    .boxed(),
                                button(text("Send"))
                                    .on_press(Messages::V2Better(V2BetterMsg::SendRoomMsg))
                                    .width(Length::Shrink)
                                    .boxed(),
                        ])
                            .spacing(5)
                            .width(Length::Fill)
                };
                let start_btn = if matches!(v2_state.game_status, GameStatus::Room) {
                    button(text("開始遊戲"))
                            .on_press(Messages::V2Better(V2BetterMsg::StartGame))
                            .boxed()
                } else {space().boxed()};
                let player_infos = v2_state.players.iter().fold(
                    Column::new().push(
                        button(text("Refresh"))
                            .on_press(Messages::V2Better(V2BetterMsg::FetchPlayer)).boxed(),
                    ),
                    |layout, player| {
                        layout.push(
                            container(
                                Row::new()
                                    .spacing(7)
                                    .push(text(player.player_id).style(|theme: &iced::Theme| {
                                        let p = theme.palette();
                                        text::Style {
                                            color: Some(p.primary.base.color),
                                            ..Default::default()
                                        }
                                    }))
                                    .push(text(player.player_ip_addr.to_string()).selectable(true)),
                            )
                            .padding(3)
                            .style(|t:&iced::Theme| {
                                let p = t.palette();
                                container::Style {
                                    border: border::Border {
                                        color: p.secondary.weak.color,
                                        width: 0.7,
                                        radius: border::Radius {
                                            top_left: 0.2,
                                            top_right: 0.5,
                                            bottom_left: 0.2,
                                            bottom_right: 0.5,
                                        },
                                    },
                                    ..Default::default()
                                }
                            }).boxed(),
                        )
                    },
                );
                    Column::with_children([
                        ip_bar.boxed(),
                        rmsg_bar.boxed(),
                        start_btn,
                        player_infos.boxed(),
                    ])
                        .spacing(5)
                        .boxed()
            }
        };
        Stack::with_children([
            content,
            self.toast.view().boxed(),
        ])
        .height(Length::Fill).width(Length::Fill)
        .boxed()
    }

    pub fn title(&self) -> String {
        format!("{} - {}", PROJECT_NAME, MEMBER_NAME)
    }

    pub fn theme(&self) -> iced::Theme {
        self.theme.clone()
    }

    pub fn subscription(&self) -> iced::Subscription<Messages> {
        iced::Subscription::none()
    }
}
