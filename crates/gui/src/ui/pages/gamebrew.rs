// SPDX-License-Identifier: GPL-3.0-only

use crate::{
    message::Message,
    state::{AppState, GAMEBREW_PAGE_SIZE, Remote},
    ui::{
        components::{my_button::my_button, my_card::my_card, search_bar::search_bar},
        pages::{errored::errored, loading::loading},
    },
};
use iced::{
    Alignment, Element, Font, Length, padding,
    widget::{Column, column, container, image, row, scrollable, space, text},
};
use lucide_icons::Icon;
use backup_core::gamebrew::{Entry, Kind, plugin_line};

/// The enable instructions of one plugin
fn steps<'a>(state: &'a AppState, slug: &str, notes: &'a str) -> Element<'a, Message> {
    let lines = match state.installed_prx.get(slug) {
        Some(paths) => paths
            .iter()
            .map(|p| plugin_line(p, notes))
            .collect::<Vec<_>>()
            .join("\n"),
        None => "game, ms0:/SEPLUGINS/<plugin>.prx, on".to_owned(),
    };
    let from_page = (!notes.is_empty()).then(|| {
        column![text("From the plugin's GameBrew page").size(14), text(notes).size(13)].spacing(3)
    });

    column![
        text("Enable it on ARK").size(14),
        text("1. Press Download. The files go to SEPLUGINS/ on your Memory Stick.").size(13),
        text("2. Open SEPLUGINS/PLUGINS.TXT (create it if missing) and add:").size(13),
        text(lines).size(13).font(Font::MONOSPACE),
        text("game = PSP games, vsh = XMB, pops = PS1 games, always = everywhere. On a PSP Go's internal storage use ef0: instead of ms0:.").size(13),
        text("3. Safely eject, then restart the PSP (or restart the XMB from the recovery menu).").size(13),
        from_page,
    ]
    .spacing(4)
    .into()
}

fn entry_row<'a>(state: &'a AppState, kind: Kind, entry: &'a Entry) -> Element<'a, Message> {
    let brew = state.brew(kind);
    let slug = entry.slug();
    let details = brew.details.get(&slug);

    let icon: Element<'_, Message> = match details.and_then(|d| d.icon.as_deref()) {
        Some(path) => image(path).width(72).height(56).into(),
        None => space().width(72).height(56).into(),
    };

    let label = match kind {
        Kind::Homebrew => "Install",
        Kind::Plugin => "Download",
    };
    let install = my_button().label(label).icon(Icon::Download);
    let can_install = state.config.mount_point().is_some()
        && !brew.installing
        && details.is_some_and(|d| d.download_url.is_some());
    let install = if can_install {
        install.on_press_with(move || Message::InstallGamebrew(kind, entry.clone()))
    } else {
        install
    };

    let steps_button = (kind == Kind::Plugin).then(|| {
        let slug = slug.clone();
        my_button()
            .label("Steps")
            .on_press_with(move || Message::ToggleSteps(slug.clone()))
    });
    let open = (kind == Kind::Plugin && state.open_steps.as_ref() == Some(&slug))
        .then(|| steps(state, &slug, details.map_or("", |d| d.instructions.as_str())));

    my_card(
        column![row![
            icon,
            column![
                text!("{}  {}", entry.title, entry.version).size(16),
                text(&entry.description),
                if entry.category.is_empty() {
                    text(&entry.author).size(12)
                } else {
                    text!("{} · {}", entry.category, entry.author).size(12)
                },
            ]
            .spacing(3)
            .width(Length::Fill),
            my_button()
                .icon(Icon::ExternalLink)
                .on_press_with(|| Message::Open(entry.page_url.clone().into())),
            steps_button,
            install,
        ]
        .spacing(10)
        .align_y(Alignment::Center), open]
        .spacing(10),
    )
    .width(Length::Fill)
    .into()
}

pub fn gamebrew(state: &AppState, kind: Kind) -> Element<'_, Message> {
    let brew = state.brew(kind);
    match &brew.list {
        Remote::NotLoaded | Remote::Loading => loading(),
        Remote::Errored(e) => column![
            container(errored(e)).height(Length::Fill),
            container(
                row![
                    my_button()
                        .label("Retry")
                        .icon(Icon::RefreshCw)
                        .on_press(Message::RefreshGamebrew(kind)),
                    my_button()
                        .label("Open GameBrew")
                        .icon(Icon::ExternalLink)
                        .on_press_with(move || Message::Open(kind.list_url().into())),
                ]
                .spacing(5)
            )
            .center_x(Length::Fill)
            .padding(20),
        ]
        .into(),
        Remote::Loaded(_) => {
            let matching = brew.matching();
            let pages = matching.len().div_ceil(GAMEBREW_PAGE_SIZE).max(1);
            let page = brew.page.min(pages - 1);

            let previous = my_button().icon(Icon::ChevronLeft);
            let previous = if page > 0 {
                previous.on_press(Message::GamebrewPage(kind, page - 1))
            } else {
                previous
            };
            let next = my_button().icon(Icon::ChevronRight);
            let next = if page + 1 < pages {
                next.on_press(Message::GamebrewPage(kind, page + 1))
            } else {
                next
            };

            let titlebar = row![
                search_bar(
                    &brew.search,
                    move |term| Message::SearchGamebrew(kind, term),
                    match kind {
                        Kind::Homebrew => "Search homebrew",
                        Kind::Plugin => "Search plugins",
                    }
                ),
                space::horizontal(),
                my_button()
                    .label("Install from file")
                    .icon(Icon::Plus)
                    .on_press(Message::PickHomebrewFiles(kind)),
                previous,
                text!("{} / {pages}", page + 1),
                next,
                my_button()
                    .icon(Icon::RefreshCw)
                    .on_press(Message::RefreshGamebrew(kind)),
            ]
            .spacing(5)
            .align_y(Alignment::Center)
            .padding(10);

            let list = matching
                .into_iter()
                .skip(page * GAMEBREW_PAGE_SIZE)
                .take(GAMEBREW_PAGE_SIZE)
                .map(|entry| entry_row(state, kind, entry))
                .collect::<Column<'_, _>>()
                .spacing(6);

            column![
                titlebar,
                scrollable(container(list).padding(padding::all(10).right(20).top(0)))
                    .width(Length::Fill),
            ]
            .into()
        }
    }
}
