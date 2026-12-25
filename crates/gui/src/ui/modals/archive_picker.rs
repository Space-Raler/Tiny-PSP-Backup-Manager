// SPDX-License-Identifier: GPL-3.0-only

use crate::{
    message::Message,
    ui::components::{
        my_button::{MyButtonKind, my_button},
        my_card::my_card,
    },
};
use iced::{
    Element, Length,
    widget::{Column, checkbox, column, container, row, rule, scrollable, space, text},
};
use backup_core::gamebrew::Choice;

pub fn archive_picker<'a>(choice: &'a Choice, picked: &[usize]) -> Element<'a, Message> {
    let items = choice
        .items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            checkbox(picked.contains(&i))
                .label(item.as_str())
                .on_toggle(move |_| Message::ToggleArchiveItem(i))
                .into()
        })
        .collect::<Column<'_, _>>()
        .spacing(8);

    let selected = my_button().label("Extract selected");
    let selected = if picked.is_empty() {
        selected
    } else {
        selected.on_press(Message::ExtractArchive(false))
    };

    my_card(
        column![
            container(text!(
                "{} has archives inside. What should be extracted?",
                choice.name
            ))
            .padding(10),
            scrollable(container(items).padding(10).width(Length::Fill)).height(220),
            rule::horizontal(1),
            row![
                my_button().label("Cancel").on_press(Message::CancelArchive),
                space::horizontal(),
                selected,
                my_button()
                    .label("Extract all")
                    .kind(MyButtonKind::Primary)
                    .on_press(Message::ExtractArchive(true)),
            ]
            .spacing(10)
            .padding(10)
        ]
        .width(600)
        .height(Length::Shrink),
    )
    .padding(0)
    .into()
}
