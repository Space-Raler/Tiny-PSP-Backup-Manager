// SPDX-License-Identifier: GPL-3.0-only

use crate::{
    message::Message,
    state::{AppState, Remote, THEMES_PAGE_SIZE},
    ui::{
        components::{
            my_button::{MyButtonKind, my_button},
            my_card::my_card,
            search_bar::search_bar,
        },
        pages::{errored::errored, loading::loading},
    },
};
use iced::{
    Alignment, Element, Length, padding,
    widget::{Column, column, row, scrollable, space, text},
};
use lucide_icons::Icon;
use backup_core::themes::{LIST_URL, PSP_ORG_TR_URL, Source, Theme};

fn theme_row<'a>(state: &'a AppState, theme: &'a Theme) -> Element<'a, Message> {
    let installed = state
        .themes
        .installed
        .iter()
        .any(|p| p.file_name().is_some_and(|n| n == theme.file_name.as_str()));

    let button = my_button()
        .label(if installed { "Installed" } else { "Install" })
        .icon(Icon::Download);
    let button = if state.config.mount_point().is_some() && !state.themes.busy && !installed {
        button.on_press_with(|| Message::InstallTheme(theme.clone()))
    } else {
        button
    };

    my_card(
        row![text(&theme.name).width(Length::Fill), button]
            .spacing(10)
            .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .into()
}

fn installed_list(state: &AppState) -> Option<Element<'_, Message>> {
    if state.themes.installed.is_empty() {
        return None;
    }
    let rows = state.themes.installed.iter().map(|path| {
        my_card(
            row![
                text!("{}", path.file_name().unwrap_or_default().display()).width(Length::Fill),
                my_button()
                    .icon(Icon::Trash)
                    .on_press_with(|| Message::AskDelete(path.clone())),
            ]
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .into()
    });

    Some(
        column![text("On your Memory Stick").size(16)]
            .extend(rows)
            .spacing(6)
            .into(),
    )
}

fn source_button(state: &AppState, source: Source, label: &'static str) -> Element<'static, Message> {
    let button = my_button()
        .label(label)
        .on_press(Message::SetThemeSource(source));
    if state.themes.source == source {
        button.kind(MyButtonKind::Primary).into()
    } else {
        button.into()
    }
}

fn psp_org_tr<'a>() -> Element<'a, Message> {
    my_card(
        column![
            text("Themes from psp.org.tr").size(16),
            text("This site blocks apps from reading its list, so browse it in your web browser."),
            text("1. Open the site and download a theme."),
            text("2. Press \"Add your own theme\" or drop the .ptf or .ctf file on this window. Unzip it first if it came in an archive."),
            my_button()
                .label("Open psp.org.tr")
                .icon(Icon::ExternalLink)
                .on_press_with(|| Message::Open(PSP_ORG_TR_URL.into())),
        ]
        .spacing(8),
    )
    .width(Length::Fill)
    .into()
}

pub fn themes(state: &AppState) -> Element<'_, Message> {
    let themes = &state.themes;

    let pspunk = themes.source == Source::Pspunk;

    let toolbar = row![
        source_button(state, Source::Pspunk, "pspunk"),
        source_button(state, Source::PspOrgTr, "psp.org.tr"),
        pspunk.then(|| search_bar(&themes.search, Message::SearchThemes, "Search themes")),
        space::horizontal(),
        my_button()
            .label("Add your own theme")
            .icon(Icon::Plus)
            .on_press(Message::PickThemes),
        pspunk.then(|| {
            my_button()
                .icon(Icon::ExternalLink)
                .on_press_with(|| Message::Open(LIST_URL.into()))
        }),
        pspunk.then(|| {
            my_button()
                .icon(Icon::RefreshCw)
                .on_press(Message::RefreshThemes)
        }),
    ]
    .spacing(5)
    .align_y(Alignment::Center);

    let hint = text(
        "Drop .ctf or .ptf files here to add them. CTF themes need the CXMB plugin.",
    )
    .size(12);

    let online: Element<'_, Message> = match &themes.list {
        Remote::NotLoaded | Remote::Loading => loading(),
        Remote::Errored(e) => errored(e),
        Remote::Loaded(list) => {
            let term = themes.search.to_lowercase();
            let matching = list
                .iter()
                .filter(|t| t.name.to_lowercase().contains(&term))
                .collect::<Vec<_>>();
            let pages = matching.len().div_ceil(THEMES_PAGE_SIZE).max(1);
            let page = themes.page.min(pages - 1);

            let previous = my_button().icon(Icon::ChevronLeft);
            let previous = if page > 0 {
                previous.on_press(Message::ThemesPage(page - 1))
            } else {
                previous
            };
            let next = my_button().icon(Icon::ChevronRight);
            let next = if page + 1 < pages {
                next.on_press(Message::ThemesPage(page + 1))
            } else {
                next
            };

            let rows = matching
                .into_iter()
                .skip(page * THEMES_PAGE_SIZE)
                .take(THEMES_PAGE_SIZE)
                .map(|theme| theme_row(state, theme))
                .collect::<Column<'_, _>>()
                .spacing(6);

            column![
                row![
                    text!("{} themes from pspunk", list.len()).size(16),
                    space::horizontal(),
                    previous,
                    text!("{} / {pages}", page + 1),
                    next,
                ]
                .spacing(5)
                .align_y(Alignment::Center),
                rows,
            ]
            .spacing(6)
            .into()
        }
    };

    let online = if pspunk { online } else { psp_org_tr() };
    let content = column![installed_list(state), online].spacing(15);

    column![
        toolbar,
        hint,
        scrollable(content.padding(padding::right(20))).height(Length::Fill),
    ]
    .spacing(10)
    .padding(10)
    .into()
}
