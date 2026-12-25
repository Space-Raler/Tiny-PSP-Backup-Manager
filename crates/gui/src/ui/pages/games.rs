// SPDX-License-Identifier: GPL-3.0-only

use crate::{
    message::Message,
    state::AppState,
    ui::{
        components::{my_button::my_button, my_card::my_card},
        pages::no_drive::no_drive,
    },
};
use iced::{
    Alignment, Element, Length, padding,
    widget::{Column, column, row, scrollable, space, text},
};
use lucide_icons::Icon;

pub fn games(state: &AppState) -> Element<'_, Message> {
    if state.config.mount_point().is_none() {
        return no_drive();
    }

    let header = row![
        text!("{} PSP game(s) on this Memory Stick", state.gamespsp.len()).size(16),
        space::horizontal(),
        state.games_busy.then_some(text("Working...")),
        my_button()
            .label("Add game to Memory Stick")
            .icon(Icon::Plus)
            .on_press(Message::PickGameFiles),
        my_button()
            .label("Rescan")
            .icon(Icon::RefreshCw)
            .on_press(Message::Refresh),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let format = state.config.psp_format();
    let target = format.extension().to_ascii_uppercase();

    let question = (!state.pending_adds.is_empty()).then(|| {
        my_card(
            column![
                text!(
                    "Convert {} game(s) to {target} while copying?",
                    state.pending_adds.len()
                ),
                row![
                    my_button()
                        .label("Convert")
                        .on_press(Message::AnswerAdd(true)),
                    my_button()
                        .label("Keep as it is")
                        .on_press(Message::AnswerAdd(false)),
                    my_button().label("Cancel").on_press(Message::CancelAdd),
                ]
                .spacing(5),
            ]
            .spacing(8),
        )
    });

    let list = state
        .gamespsp
        .iter()
        .map(|game| {
            let mib = game.size as f64 / (1024.0 * 1024.0);
            let button = game
                .path
                .as_ref()
                .filter(|p| backup_core::gamespsp::differs(p, format) && !state.games_busy)
                .map(|p| {
                    my_button()
                        .label("Convert")
                        .on_press(Message::ConvertGameFile(p.clone()))
                });
            my_card(
                row![
                    column![
                        text(&game.name),
                        text!("{}  ·  {mib:.0} MiB", game.info).size(12),
                    ]
                    .width(Length::Fill),
                    button,
                ]
                .align_y(Alignment::Center),
            )
            .into()
        })
        .collect::<Column<'_, _>>()
        .spacing(6);

    let empty = state.gamespsp.is_empty().then_some(text(
        "No games found. Checked the ISO and PSP/GAME folders.",
    ));

    column![header, question, empty, scrollable(list.padding(padding::right(20))).height(Length::Fill)]
        .spacing(10)
        .padding(10)
        .into()
}
