// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

use crate::{
    config::ui::settings::settings,
    message::Message,
    state::AppState,
    ui::{
        components::{notifications::notifications, sidebar::sidebar},
        modals::{archive_picker::archive_picker, delete_dir::delete_dir},
        pages::{Page, about::about, cfw::cfw, gamebrew::gamebrew, games::games, themes::themes},
    },
};
use iced::{
    Background, Element, Length, Theme, color,
    widget::{container, opaque, row, stack},
};
use backup_core::gamebrew::Kind;

pub fn view(state: &AppState) -> Element<'_, Message> {
    let content = stack![
        row![
            sidebar(state),
            container(match state.current_page {
                Page::Games => games(state),
                Page::Gamebrew => gamebrew(state, Kind::Homebrew),
                Page::Plugins => gamebrew(state, Kind::Plugin),
                Page::Themes => themes(state),
                Page::Cfw => cfw(state),
                Page::Settings => settings(&state.config).map(Message::Config),
                Page::About => about(state),
            })
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|theme: &Theme| container::Style {
                border: container::bordered_box(theme).border.rounded(10),
                ..container::bordered_box(theme)
            })
        ],
        state.delete_path.as_deref().map(|path| {
            opaque(
                container(delete_dir(path))
                .center(Length::Fill)
                .style(|theme: &Theme| container::Style {
                    background: Some(Background::Color(color!(0, 0, 0, 0.7))), // semi-transparent black
                    ..container::transparent(theme)
                }),
            )
        }),
        state.archive_queue.front().map(|choice| {
            opaque(
                container(archive_picker(choice, &state.archive_picked))
                    .center(Length::Fill)
                    .style(|theme: &Theme| container::Style {
                        background: Some(Background::Color(color!(0, 0, 0, 0.7))),
                        ..container::transparent(theme)
                    }),
            )
        }),
        state.notifications.has_notifications().then(
            || {
                container(notifications(state))
                    .align_right(Length::Fill)
                    .align_bottom(Length::Fill)
            }
        )
    ];

    // fill title bar
    #[cfg(target_os = "macos")]
    let content = iced::widget::column![
        iced::widget::rule::horizontal(32).style(|theme: &Theme| iced::widget::rule::Style {
            color: theme.palette().background,
            ..iced::widget::rule::default(theme)
        }),
        content
    ];

    content.into()
}
