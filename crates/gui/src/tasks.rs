// SPDX-License-Identifier: GPL-3.0-only

use crate::{
    message::Message,
    notifications::notification::Notification,
    state::{AppState, GAMEBREW_PAGE_SIZE, Remote},
    ui::pages::Page,
};
use iced::Task;
use smol::{channel::unbounded, fs, unblock};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use backup_core::{
    cfw,
    config::{Config, contents::PspFormat},
    drive_info::DriveInfoState,
    gamebrew::{self, Entry, Kind},
    gamespsp,
    themes::{self, Theme},
};

impl AppState {
    pub fn init_task(&self) -> Task<Message> {
        let data_dir = self.data_dir;

        Task::perform(unblock(move || Config::load(data_dir)), Message::GotConfig)
    }

    pub fn get_drive_info_task(&mut self) -> Task<Message> {
        let Some(mount_point) = self.config.mount_point() else {
            return Task::none();
        };

        let mount_point = <Box<Path>>::from(mount_point);
        self.drive = DriveInfoState::Loading;

        Task::perform(
            unblock(move || DriveInfoState::load(&mount_point)),
            Message::GotDrive,
        )
    }

    pub fn delete_dir_task(&mut self, path: PathBuf) -> Task<Message> {
        self.delete_path = None;

        Task::perform(
            async move {
                if path.is_file() {
                    fs::remove_file(path).await
                } else {
                    fs::remove_dir_all(path).await
                }
            },
            |res| Message::Deleted(res.map_err(|e| e.to_string())),
        )
    }

    pub fn refresh_sd_report(&mut self) -> Task<Message> {
        let Some(sd) = self.config.mount_point() else {
            self.cfw.report = None;
            return Task::none();
        };
        let sd = <Box<Path>>::from(sd);

        Task::perform(unblock(move || cfw::detect(&sd)), Message::GotSdReport)
    }

    pub fn install_ark_task(&mut self, update: bool) -> Task<Message> {
        let Some(mount_point) = self.config.mount_point() else {
            return Task::none();
        };
        if self.cfw.busy {
            return Task::none();
        }
        self.cfw.busy = true;
        let mount_point = <Box<Path>>::from(mount_point);

        Task::perform(
            unblock(move || {
                cfw::install_ark(&mount_point, update).map_err(|e| format!("{e:#}"))
            }),
            Message::CfwFilesDone,
        )
    }

    pub fn load_gamebrew_task(&mut self, kind: Kind, force_refresh: bool) -> Task<Message> {
        self.brew_mut(kind).list = Remote::Loading;
        let data_dir = self.data_dir;

        Task::perform(
            unblock(move || {
                gamebrew::load_list(data_dir, kind, force_refresh)
                    .map(Arc::from)
                    .map_err(|e| format!("{e:#}"))
            }),
            move |res| Message::GotGamebrew(kind, res),
        )
    }

    /// Fetches icons for the visible page, one request at a time
    pub fn gamebrew_details_task(&mut self, kind: Kind) -> Task<Message> {
        if let Some(handle) = self.brew_mut(kind).icons_task.take() {
            handle.abort();
        }
        let brew = self.brew(kind);
        let wanted = brew
            .matching()
            .into_iter()
            .skip(brew.page * GAMEBREW_PAGE_SIZE)
            .take(GAMEBREW_PAGE_SIZE)
            .filter(|e| !brew.details.contains_key(&e.slug()))
            .cloned()
            .collect::<Vec<_>>();
        let data_dir = self.data_dir;

        let (tx, rx) = unbounded();
        std::thread::spawn(move || {
            for entry in wanted {
                // the receiver is gone once the user moves to another page
                if tx.is_closed() {
                    break;
                }
                if let Ok(details) = gamebrew::load_details(data_dir, kind, &entry) {
                    let _ = tx.try_send((entry.slug(), details));
                }
            }
        });

        let (task, handle) = Task::stream(rx)
            .map(move |(slug, details)| Message::GotGamebrewDetails(kind, slug, details))
            .abortable();
        self.brew_mut(kind).icons_task = Some(handle);
        task
    }

    pub fn install_gamebrew_task(&mut self, kind: Kind, entry: Entry) -> Task<Message> {
        let Some(mount_point) = self.config.mount_point() else {
            return Task::none();
        };
        let mount_point = <Box<Path>>::from(mount_point);
        self.brew_mut(kind).installing = true;
        self.notifications
            .push(Notification::info(format!("Installing {}", entry.title)));
        let data_dir = self.data_dir;

        Task::perform(
            unblock(move || {
                gamebrew::install(data_dir, &mount_point, kind, &entry).map_err(|e| format!("{e:#}"))
            }),
            move |res| Message::GamebrewInstalled(kind, res),
        )
    }

    pub fn refresh_all_task(&mut self) -> Task<Message> {
        Task::batch([
            self.scan_games_task(),
            self.refresh_sd_report(),
            self.scan_themes_task(),
            self.get_drive_info_task(),
        ])
    }

    pub fn add_games_task(
        &mut self,
        paths: Vec<PathBuf>,
        format: Option<PspFormat>,
    ) -> Task<Message> {
        let Some(sd) = self.config.mount_point() else {
            return Task::none();
        };
        if self.games_busy {
            return Task::none();
        }
        let sd = <Box<Path>>::from(sd);
        self.games_busy = true;

        Task::perform(
            unblock(move || {
                paths
                    .iter()
                    .map(|p| backup_core::gamespsp::add(p, &sd, format).map_err(|e| format!("{e:#}")))
                    .collect()
            }),
            Message::GameFilesDone,
        )
    }

    /// Reads the card in the background, the old list stays on screen meanwhile
    pub fn scan_games_task(&mut self) -> Task<Message> {
        let Some(sd) = self.config.mount_point() else {
            self.gamespsp.clear();
            return Task::none();
        };
        let sd = <Box<Path>>::from(sd);

        Task::perform(unblock(move || gamespsp::scan(&sd)), Message::GotGames)
    }

    pub fn scan_themes_task(&mut self) -> Task<Message> {
        let Some(sd) = self.config.mount_point() else {
            self.themes.installed.clear();
            return Task::none();
        };
        let sd = <Box<Path>>::from(sd);

        Task::perform(
            unblock(move || themes::installed(&sd)),
            Message::GotInstalledThemes,
        )
    }

    pub fn load_themes_task(&mut self, force_refresh: bool) -> Task<Message> {
        self.themes.list = Remote::Loading;
        let data_dir = self.data_dir;

        Task::perform(
            unblock(move || {
                themes::load_list(data_dir, force_refresh)
                    .map(Arc::from)
                    .map_err(|e| format!("{e:#}"))
            }),
            Message::GotThemes,
        )
    }

    pub fn install_theme_task(&mut self, theme: Theme) -> Task<Message> {
        let Some(sd) = self.config.mount_point() else {
            return Task::none();
        };
        if self.themes.busy {
            return Task::none();
        }
        self.themes.busy = true;
        self.notifications
            .push(Notification::info(format!("Downloading {}", theme.name)));
        let sd = <Box<Path>>::from(sd);

        Task::perform(
            unblock(move || themes::install(&sd, &theme).map_err(|e| format!("{e:#}"))),
            Message::ThemeInstalled,
        )
    }

    pub fn add_themes_task(&mut self, paths: Vec<PathBuf>) -> Task<Message> {
        let Some(sd) = self.config.mount_point() else {
            self.notifications
                .push(Notification::error("Select your Memory Stick first"));
            return Task::none();
        };
        let sd = <Box<Path>>::from(sd);

        Task::perform(
            unblock(move || {
                paths
                    .iter()
                    .map(|p| themes::add(&sd, p).map_err(|e| format!("{e:#}")))
                    .collect()
            }),
            Message::ThemesDone,
        )
    }

    pub fn install_homebrew_files_task(&mut self, kind: Kind, paths: Vec<PathBuf>) -> Task<Message> {
        let Some(sd) = self.config.mount_point() else {
            self.notifications
                .push(Notification::error("Select your Memory Stick first"));
            return Task::none();
        };
        let sd = <Box<Path>>::from(sd);

        Task::perform(
            unblock(move || {
                paths
                    .iter()
                    .map(|p| gamebrew::install_file(&sd, kind, p).map_err(|e| format!("{e:#}")))
                    .collect()
            }),
            Message::HomebrewFilesDone,
        )
    }

    fn open_brew_task(&mut self, kind: Kind) -> Task<Message> {
        match self.brew(kind).list {
            Remote::NotLoaded | Remote::Errored(_) => self.load_gamebrew_task(kind, false),
            _ => self.gamebrew_details_task(kind),
        }
    }

    pub fn extract_archive_task(&mut self, all: bool) -> Task<Message> {
        let Some(sd) = self.config.mount_point() else {
            self.notifications
                .push(Notification::error("Select your Memory Stick first"));
            return Task::none();
        };
        let sd = <Box<Path>>::from(sd);
        let Some(choice) = self.archive_queue.pop_front() else {
            return Task::none();
        };
        let mut picked = std::mem::take(&mut self.archive_picked);
        if all {
            picked = (0..choice.items.len()).collect();
        }
        picked.sort_unstable();
        self.notifications
            .push(Notification::info(format!("Extracting {}", choice.name)));

        Task::perform(
            unblock(move || {
                gamebrew::install_choice(&sd, &choice, &picked)
                    .into_iter()
                    .map(|res| res.map_err(|e| format!("{e:#}")))
                    .collect()
            }),
            Message::HomebrewFilesDone,
        )
    }

    pub fn navigate_to_task(&mut self, page: Page) -> Task<Message> {
        self.current_page = page;

        match page {
            Page::Games => self.scan_games_task(),
            Page::Cfw => self.refresh_sd_report(),
            Page::Gamebrew => self.open_brew_task(Kind::Homebrew),
            Page::Plugins => self.open_brew_task(Kind::Plugin),
            Page::Themes => {
                let list = match self.themes.list {
                    Remote::NotLoaded | Remote::Errored(_) => self.load_themes_task(false),
                    _ => Task::none(),
                };
                Task::batch([list, self.scan_themes_task()])
            }
            Page::Settings | Page::About => Task::none(),
        }
    }
}
