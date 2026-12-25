// SPDX-License-Identifier: GPL-3.0-only

use crate::{
    message::Message,
    notifications::notification_list::NotificationList,
    ui::{pages::Page, theme},
};
use iced::{Subscription, Task, Theme};
use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    sync::Arc,
};
use backup_core::{
    cfw::SdReport,
    config::{Config, contents::ThemePreference},
    drive_info::DriveInfoState,
    gamebrew::{Choice, Details, Entry, Kind},
    gamespsp::GamePsp,
    themes,
};

#[derive(Default)]
pub struct CfwState {
    pub report: Option<SdReport>,
    pub busy: bool,
    /// Current page of the install walkthrough, when it is open
    pub step: Option<usize>,
    /// Same, for the walkthrough that makes it permanent
    pub permanent_step: Option<usize>,
}

/// A list downloaded from a website
#[derive(Default)]
pub enum Remote<T> {
    #[default]
    NotLoaded,
    Loading,
    Loaded(Arc<[T]>),
    Errored(String),
}

#[derive(Default)]
pub struct ThemesState {
    pub source: themes::Source,
    pub list: Remote<themes::Theme>,
    pub installed: Vec<PathBuf>,
    pub search: String,
    pub page: usize,
    pub busy: bool,
}

pub const THEMES_PAGE_SIZE: usize = 30;

#[derive(Default)]
pub struct GamebrewState {
    pub list: Remote<Entry>,
    pub search: String,
    pub page: usize,
    /// by entry slug
    pub details: HashMap<String, Details>,
    pub installing: bool,
    pub icons_task: Option<iced::task::Handle>,
}

pub const GAMEBREW_PAGE_SIZE: usize = 24;

impl GamebrewState {
    pub fn matching(&self) -> Vec<&Entry> {
        let Remote::Loaded(entries) = &self.list else {
            return Vec::new();
        };
        entries
            .iter()
            .filter(|e| e.matches_search(&self.search))
            .collect()
    }
}

pub struct AppState {
    pub config: Config,
    pub data_dir: &'static Path,
    pub notifications: NotificationList,
    pub drive: DriveInfoState,
    pub gamespsp: Vec<GamePsp>,
    /// Files waiting for an answer to "convert?"
    pub pending_adds: Vec<PathBuf>,
    pub games_busy: bool,
    pub current_page: Page,
    /// Shown in the confirmation dialog
    pub delete_path: Option<PathBuf>,
    pub cfw: CfwState,
    pub gamebrew: GamebrewState,
    pub themes: ThemesState,
    pub plugins: GamebrewState,
    /// Plugin whose enable steps are shown
    pub open_steps: Option<String>,
    /// .prx paths installed this session, by entry slug
    pub installed_prx: HashMap<String, Vec<String>>,
    /// Archives waiting for you to pick what to extract
    pub archive_queue: VecDeque<Choice>,
    pub archive_picked: Vec<usize>,
}

impl AppState {
    pub fn boot(data_dir: &'static Path) -> impl Fn() -> (Self, Task<Message>) {
        move || {
            let state = Self {
                data_dir,
                config: Config::load(data_dir),
                notifications: NotificationList::new(data_dir),
                drive: DriveInfoState::Loading,
                gamespsp: Vec::new(),
                pending_adds: Vec::new(),
                games_busy: false,
                current_page: Page::Games,
                delete_path: None,
                cfw: CfwState::default(),
                gamebrew: GamebrewState::default(),
                themes: ThemesState::default(),
                plugins: GamebrewState::default(),
                open_steps: None,
                installed_prx: HashMap::new(),
                archive_queue: VecDeque::new(),
                archive_picked: Vec::new(),
            };

            let task = state.init_task();

            (state, task)
        }
    }

    pub fn brew(&self, kind: Kind) -> &GamebrewState {
        match kind {
            Kind::Homebrew => &self.gamebrew,
            Kind::Plugin => &self.plugins,
        }
    }

    pub fn brew_mut(&mut self, kind: Kind) -> &mut GamebrewState {
        match kind {
            Kind::Homebrew => &mut self.gamebrew,
            Kind::Plugin => &mut self.plugins,
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        iced::event::listen_with(|event, _status, _id| {
            if let iced::Event::Window(iced::window::Event::FileDropped(path)) = event {
                Some(Message::FileDropped(path))
            } else {
                None
            }
        })
    }

    pub fn theme(&self) -> Option<Theme> {
        match self.config.theme_preference() {
            ThemePreference::System => theme::system(),
            ThemePreference::Light => Some(theme::light()),
            ThemePreference::Dark => Some(theme::dark()),
        }
    }
}
