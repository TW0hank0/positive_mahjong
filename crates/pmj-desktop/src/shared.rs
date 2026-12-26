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
    self, Background, Border, Length, Widget, alignment, border,
    widget::{Column, Row, button, container, progress_bar, rule, scrollable, space, text},
};
use std::time;
use tracing::info;

use pmj_shared::shared::{FONT_NOTO_SANS_REG_BYTES, ICON_PNG_BYTES, PROJECT_NAME, PROJECT_VERSION};

pub const FONT_NOTO_SANS_REG: iced::font::Font = iced::font::Font::new("Noto Sans TC");
pub const FONT_MATERIAL_SYMBOLS_OUTLINED: iced::font::Font =
    iced::font::Font::new("Material Symbols Outlined");

#[derive(Debug)]
pub enum ContainerStyles {
    PrimaryOutlined,
    SecondaryOutlined,
    BackgroundOutlined,
}

impl ContainerStyles {
    pub fn style(&self) -> impl Fn(&iced::Theme) -> container::Style {
        match self {
            Self::PrimaryOutlined => |theme: &iced::Theme| {
                let p = theme.palette();
                container::Style {
                    border: Border {
                        color: p.primary.base.color,
                        width: 0.7,
                        radius: border::radius(8),
                    },
                    ..Default::default()
                }
            },
            Self::SecondaryOutlined => |theme: &iced::Theme| {
                let p = theme.palette();
                container::Style {
                    border: Border {
                        color: p.secondary.base.color,
                        width: 0.7,
                        radius: border::radius(8),
                    },
                    ..Default::default()
                }
            },
            Self::BackgroundOutlined => |theme: &iced::Theme| {
                let p = theme.palette();
                container::Style {
                    border: Border {
                        color: p.background.strong.color,
                        width: 0.7,
                        radius: border::radius(8),
                    },
                    ..Default::default()
                }
            },
        }
    }
}

#[derive(Debug)]
pub enum ButtonStyles {
    PrimaryRounded,
    PrimaryOutlined,
}

impl ButtonStyles {
    pub fn style(&self) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
        match self {
            Self::PrimaryRounded => |theme: &iced::Theme, status: button::Status| {
                let p = theme.palette();
                button::Style {
                    background: Some(iced::Background::Color(match status {
                        button::Status::Active
                        | button::Status::Hovered
                        | button::Status::Pressed => p.primary.base.color,
                        button::Status::Disabled => p.primary.weak.color,
                    })),
                    text_color: match status {
                        button::Status::Active
                        | button::Status::Hovered
                        | button::Status::Pressed => p.primary.base.text,
                        button::Status::Disabled => p.primary.weak.text,
                    },
                    border: Border {
                        width: 2.0,
                        radius: match status {
                            button::Status::Active | button::Status::Disabled => border::radius(8),
                            button::Status::Hovered => border::radius(12),
                            button::Status::Pressed => border::radius(16),
                        },
                        color: match status {
                            button::Status::Active | button::Status::Disabled => {
                                iced::Color::TRANSPARENT
                            }
                            button::Status::Hovered | button::Status::Pressed => {
                                p.primary.strong.color
                            }
                        },
                    },
                    shadow: iced::Shadow {
                        color: iced::Color::TRANSPARENT,
                        ..Default::default()
                    },
                    ..Default::default()
                }
            },
            Self::PrimaryOutlined => |theme: &iced::Theme, status: button::Status| {
                let p = theme.palette();
                button::Style {
                    background: match status {
                        button::Status::Disabled => {
                            Some(iced::Background::Color(p.background.weak.color))
                        }
                        _ => None,
                    },
                    text_color: p.background.base.text,
                    border: Border {
                        width: match status {
                            button::Status::Active | button::Status::Disabled => 1.2,
                            button::Status::Hovered => 1.5,
                            button::Status::Pressed => 0.7,
                        },
                        color: match status {
                            button::Status::Active | button::Status::Disabled => {
                                p.background.strong.color
                            }
                            button::Status::Hovered => p.primary.weak.color,
                            button::Status::Pressed => p.primary.strong.color,
                        },
                        radius: border::radius(match status {
                            button::Status::Active
                            | button::Status::Disabled
                            | button::Status::Hovered => 10,
                            button::Status::Pressed => 6,
                        }),
                    },
                    ..Default::default()
                }
            },
        }
    }
}

pub fn iced_window_settings() -> iced::window::Settings {
    let img = image::load_from_memory_with_format(ICON_PNG_BYTES, image::ImageFormat::Png)
        .unwrap()
        .into_rgba8();
    let (img_width, img_height) = img.dimensions();
    iced::window::Settings {
        maximized: true,
        min_size: Some(iced::Size::new(480.0, 270.0)),
        icon: iced::window::icon::from_rgba(img.into_raw(), img_width, img_height).ok(),
        position: iced::window::Position::Centered,
        ..Default::default()
    }
}
pub fn iced_app_settings(member_name: &str) -> iced::Settings {
    iced::Settings {
        id: Some(format!("{} - {}", member_name, PROJECT_NAME)),
        text_size: iced::Pixels::from(24),
        font: FONT_NOTO_SANS_REG,
        vsync: true,
        fonts: vec![std::borrow::Cow::from(FONT_NOTO_SANS_REG_BYTES)],
        backend: iced::backend::Backend::Hardware(if cfg!(windows) {
            iced::backend::Api::DirectX12
        } else {
            iced::backend::Api::Best
        }),
        ..Default::default()
    }
}

#[derive(Debug)]
pub struct ToastManager {
    new_toasts: Vec<(Toast, time::Instant)>,
    toasts: Vec<Toast>,
}

impl ToastManager {
    pub fn new() -> Self {
        Self {
            new_toasts: Vec::new(),
            toasts: Vec::new(),
        }
    }
    pub fn new_and_add(member_name: String) -> Self {
        let mut instance = Self::new();
        instance.add(Toast::new(format!(
            "{} - {} v{}",
            member_name, PROJECT_NAME, PROJECT_VERSION
        )));
        instance
    }
    pub fn is_new_empty(&self) -> bool {
        self.new_toasts.is_empty()
    }
    pub fn add(&mut self, toast: Toast) {
        info!("Add toast: {:?}", toast);
        self.new_toasts.push((toast, time::Instant::now()));
    }
    pub fn process(&mut self) {
        let mut indexes = Vec::new();
        for (index, (_toast, instant)) in self.new_toasts.iter().enumerate() {
            if instant.elapsed() > time::Duration::from_secs(7) {
                indexes.push(index);
            }
        }
        for i in indexes {
            let (t, _) = self.new_toasts.remove(i);
            self.toasts.push(t);
        }
    }
    pub fn view<'a, Message: 'static>(&self) -> impl iced::Widget<Message> {
        if !self.new_toasts.is_empty() {
            let mut reverse_toasts = self.new_toasts.clone();
            reverse_toasts.reverse();
            let layout = reverse_toasts.into_iter().fold(
                Column::new().padding(5).spacing(10),
                |layout, (toast, instant)| {
                    let content = {
                        let mut layout = Column::new().padding(5);
                        if let Some(title) = toast.title {
                            layout = layout.push(text(title).size(28))
                        }
                        layout = layout.push(text(toast.msg).size(22));
                        layout
                    };
                    let timeleft = Row::new()
                        .padding(3)
                        .spacing(5)
                        .push(
                            text(format!("{:?}", toast.level))
                                .align_y(alignment::Vertical::Center)
                                .size(12)
                                .boxed(),
                        )
                        .push(
                            progress_bar(0.0..=10.0, instant.elapsed().as_secs_f32())
                                .girth(Length::Fixed(3.0))
                                .style(|theme: &iced::Theme| {
                                    let p = theme.palette();
                                    progress_bar::Style {
                                        background: Background::Color(p.background.weak.color),
                                        bar: Background::Color(p.primary.base.color),
                                        border: iced::Border {
                                            radius: border::Radius {
                                                top_left: 0.1,
                                                top_right: 0.1,
                                                bottom_left: 0.5,
                                                bottom_right: 0.5,
                                            },
                                            ..Default::default()
                                        },
                                    }
                                })
                                .boxed(),
                        )
                        .boxed();
                    let tlayout = Column::with_children([content.boxed(), timeleft.boxed()])
                        .spacing(10)
                        .padding(5)
                        .width(Length::Fixed(475.0));
                    layout.push(container(tlayout).style(move |theme: &iced::Theme| {
                        let p = theme.palette();
                        container::Style {
                            background: Some(Background::Color(p.background.base.color)),
                            border: iced::Border {
                                color: match toast.level {
                                    ToastLevel::Error => p.danger.base.color,
                                    ToastLevel::Info => p.secondary.base.color,
                                    ToastLevel::Sucessful => p.success.base.color,
                                    ToastLevel::Warning => p.warning.base.color,
                                },
                                width: 3.0,
                                radius: iced::border::radius(2),
                            },
                            ..Default::default()
                        }
                    }))
                },
            );
            container(
                scrollable(layout).direction(scrollable::Direction::Vertical(
                    scrollable::Scrollbar::new()
                        .width(5)
                        .anchor(scrollable::Anchor::End)
                        .scroller_width(10)
                        .spacing(3),
                )),
            )
            .height(Length::Fill)
            .align_y(alignment::Vertical::Bottom)
            .width(Length::Fill)
            .align_x(alignment::Horizontal::Right)
            .boxed()
        } else {
            space().boxed()
        }
    }
}

impl Default for ToastManager {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct Toast {
    level: ToastLevel,
    msg: String,
    title: Option<String>,
}
impl Default for Toast {
    fn default() -> Self {
        Self {
            level: ToastLevel::default(),
            msg: String::new(),
            title: None,
        }
    }
}

impl From<&str> for Toast {
    fn from(value: &str) -> Self {
        Self::new(value.into())
    }
}

impl Toast {
    pub fn new(msg: String) -> Self {
        Self {
            msg,
            ..Default::default()
        }
    }
    pub fn set_sucessful(self) -> Self {
        Self {
            level: ToastLevel::Sucessful,
            ..self
        }
    }
    pub fn set_info(mut self) -> Self {
        self.level = ToastLevel::Info;
        self
    }
    pub fn set_warning(mut self) -> Self {
        self.level = ToastLevel::Warning;
        self
    }
    pub fn set_error(mut self) -> Self {
        self.level = ToastLevel::Error;
        self
    }
    pub fn set_title(mut self, t: String) -> Self {
        self.title = Some(t);
        self
    }
}

#[derive(Debug, Clone, Default)]
pub enum ToastLevel {
    Sucessful,
    #[default]
    Info,
    Warning,
    Error,
}

pub fn title_bar<'a, Message: 'static>(crate_name: &str) -> impl iced::Widget<Message> {
    Column::with_children([
        Row::with_children([
            text(pmj_shared::shared::PROJECT_NAME)
                .size(28)
                .align_y(alignment::Vertical::Bottom)
                .boxed(),
            container(
                text(crate_name)
                    .size(20)
                    .align_y(alignment::Vertical::Bottom),
            )
            .padding(3)
            .style(ContainerStyles::PrimaryOutlined.style())
            .boxed(),
            text(format!("v{}", pmj_shared::shared::PROJECT_VERSION))
                .size(20)
                .align_y(alignment::Vertical::Bottom)
                .boxed(),
        ])
        .spacing(5)
        .align_y(alignment::Vertical::Bottom)
        .boxed(),
        rule::horizontal(0.5).boxed(),
    ])
    .spacing(5)
}
